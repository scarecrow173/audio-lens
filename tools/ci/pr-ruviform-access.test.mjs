import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const action =
  "scarecrow173/actions/actions/ruviform-dep-access@fee0a5bca68ead552d78fdd805e328aa23a7ab87";
const title = "Verify locked Ruviform via anonymous access";
const workflow = readFileSync(
  new URL("../../.github/workflows/pr-fast-check.yml", import.meta.url),
  "utf8",
);
const verify = "          verify_lockfile: 'true'";

function assertAnonymousLockedAccess(source) {
  const lines = source.split(/\r?\n/).filter((line) => !line.trimStart().startsWith("#"));
  const active = lines.join("\n");
  assert.doesNotMatch(
    active,
    /\b(?:deploy[-_]key|ssh-key|GIT_SSH_COMMAND|GH_TOKEN|GITHUB_TOKEN)\b|\bsecrets\s*(?:\.|\[)|persist-credentials:\s*true\b/i,
    "PR dependency access cannot acquire credentials",
  );

  const labels = lines.flatMap((line, i) =>
    line.startsWith("      - name: ") ? [[line.slice("      - name: ".length), i]] : [],
  );
  const offset = (name) => {
    const found = labels.filter(([label]) => label === name);
    assert.equal(found.length, 1, `expected exactly one ${name} step`);
    return found[0][1];
  };
  const fields = (position) => {
    const next = labels.find(([, index]) => index > position)?.[1] ?? lines.length;
    return lines.slice(position + 1, next).filter((line) => line.trim());
  };
  const position = offset(title);
  assert.ok(
    fields(offset("Check out target revision")).includes("          persist-credentials: false"),
    "checkout must not persist credentials",
  );
  assert.deepEqual(
    fields(position),
    [
      "        if: steps.precheck.outputs.skip != 'true'",
      `        uses: ${action}`,
      "        with:",
      verify,
    ],
    "expected pinned anonymous access in every real build and strict lock validation",
  );
  assert.ok(
    offset("Verify checkout revision") < position &&
      position < offset("Resolve impacted Cargo packages") &&
      position < offset("Verify selected Rust scope, tests and product links"),
    "dependency access must follow checkout proof and precede Cargo validation",
  );
}

test("PR Fast Check verifies the exact Cargo.lock Ruviform revision without credentials", () => {
  assertAnonymousLockedAccess(workflow);
});

test("PR dependency access guard rejects a key, a bypass and a mutable action ref", () => {
  const keyReference = ["$", "{{ secrets.RUVIFORM_DEPLOY_KEY }}"].join("");
  const keyed = workflow.replace(
    verify,
    [verify, `          deploy_key: ${keyReference}`].join("\n"),
  );
  assert.throws(() => assertAnonymousLockedAccess(keyed), /cannot acquire credentials/);

  const persisted = workflow.replace("          persist-credentials: false\n", "");
  assert.throws(
    () => assertAnonymousLockedAccess(persisted),
    /checkout must not persist credentials/,
  );

  const weak = workflow.replace(verify, "          verify_lockfile: 'false'");
  assert.throws(() => assertAnonymousLockedAccess(weak), /strict lock validation/);

  const skipped = workflow.replace(
    `        uses: ${action}`,
    `        if: false\n        uses: ${action}`,
  );
  assert.throws(
    () => assertAnonymousLockedAccess(skipped),
    /pinned anonymous access in every real build/,
  );

  const mutable = workflow.replace(action, "scarecrow173/actions/actions/ruviform-dep-access@main");
  assert.throws(
    () => assertAnonymousLockedAccess(mutable),
    /pinned anonymous access in every real build/,
  );
});

function assertPullRequestMachine(source) {
  const expr = (text) => ["$", "{{ ", text, " }}"].join("");
  assert.ok(!source.includes("pull_request_target:"));
  assert.match(source, / {2}merge_group:\n {4}types: \[checks_requested\]/);
  assert.ok(
    source.includes(
      ["  cancel-in-progress: ", expr("github.event_name == 'pull_request'")].join(""),
    ),
  );
  assert.ok(
    source.includes(
      ["fetch-depth: ", expr("github.event_name == 'pull_request' && '0' || '2'")].join(""),
    ),
  );
  assert.match(source, /github[.]event[.]merge_group[.]base_ref == 'refs\/heads\/main'/);
  const [admission, steps] = source.split("\n    steps:\n");
  assert.ok(steps, "expected PR Fast Check steps");
  assert.doesNotMatch(admission, /merge_group[.]head_sha/, "stale MQ events must fail, not skip");
  const checkoutProof = steps.match(
    / {6}- name: Verify checkout revision\n([\s\S]*?)\n {6}- name: Determine diff and test growth/,
  )?.[1];
  assert.ok(checkoutProof, "require checkout proof before choosing scope");
  assert.doesNotMatch(checkoutProof, /^ {8}if:/m, "checkout proof must be unconditional");
  assert.ok(checkoutProof.includes(`event-sha: ${expr("github.sha")}`));
  assert.ok(
    checkoutProof.includes(
      "expected-sha: " +
        expr("github.event_name == 'merge_group' && github.event.merge_group.head_sha || ''"),
    ),
    "bind merge-group head separately from the checked event commit",
  );
  assert.ok(
    checkoutProof.includes(`expected-required: ${expr("github.event_name == 'merge_group'")}`),
    "missing merge-group head must fail; ordinary PRs only require event-sha",
  );
  assert.match(source, /!github[.]event[.]pull_request[.]draft/);
  assert.match(
    source,
    /github[.]event[.]pull_request[.]head[.]repo[.]full_name == github[.]repository/,
  );
  assert.match(source, /permissions:\n {2}contents: read\n/);
  assert.doesNotMatch(
    source,
    /cache_save:\s*['"]?true|contents:\s*write|continue-on-error:\s*true|mode:\s*read-write/,
  );
}

test("PR and MQ retain distinct scope and no simulated fork pass", () => {
  assertPullRequestMachine(workflow);
  for (const [from, to] of [
    ["'0' || '2'", "0 || 2"],
    ["cancel-in-progress:", "not-cancel-in-progress:"],
    ["head.repo.full_name == github.repository", "head.repo.full_name != github.repository"],
    ["merge_group.head_sha || ''", "github.sha || ''"],
    ["          expected-required:", "          ignored-required:"],
    [
      "github.event.merge_group.base_ref == 'refs/heads/main')",
      "github.event.merge_group.base_ref == 'refs/heads/main' && github.event.merge_group.head_sha == github.sha)",
    ],
    ['cache_save: "false"', 'cache_save: "true"'],
  ]) {
    assert.throws(() => assertPullRequestMachine(workflow.replace(from, to)), Error, from);
  }
});
