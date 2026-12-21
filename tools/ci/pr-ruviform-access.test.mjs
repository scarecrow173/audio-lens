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
  assert.match(
    source,
    /on:\n {2}pull_request:\n {4}branches: \[main\]\n {4}types: \[opened, reopened, synchronize, ready_for_review\]\n\npermissions:/,
  );
  assert.doesNotMatch(source, /pull_request_target:|merge_group:|workflow_dispatch:/);
  assert.ok(
    source.includes(
      `group: pr-fast-check-${expr("github.event.pull_request.number")}\n  cancel-in-progress: true`,
    ),
  );
  const [, job] = source.split("\njobs:\n");
  assert.ok(job, "expected PR Fast Check job");
  assert.match(job, /fetch-depth: 0\n {10}lfs: false\n {10}persist-credentials: false/);
  assert.match(job, /vars[.]PR_FAST_CHECK_DISABLED != '1'/);
  assert.match(job, /!github[.]event[.]pull_request[.]draft/);
  assert.match(
    job,
    /github[.]event[.]pull_request[.]head[.]repo[.]full_name == github[.]repository/,
  );
  assert.match(job, /\n {10}profile: build\n/);
  assert.match(source, /permissions:\n {2}contents: read\n/);
  assert.doesNotMatch(
    source,
    /git[- ]lfs|test-ui-gpui|cache_save:\s*['"]?true|contents:\s*write|continue-on-error:\s*true|mode:\s*read-write/i,
  );
}

test("PR-only triggers, scope and anonymous checkout have no LFS or remote cache writes", () => {
  assertPullRequestMachine(workflow);
  for (const [from, to] of [
    ["fetch-depth: 0", "fetch-depth: 2"],
    ["lfs: false", "lfs: true"],
    ["cancel-in-progress: true", "cancel-in-progress: false"],
    ["head.repo.full_name == github.repository", "head.repo.full_name != github.repository"],
    ["profile: build", "profile: headless"],
    ['cache_save: "false"', 'cache_save: "true"'],
    ["with:\n          profile: build", "run: git lfs pull"],
  ]) {
    assert.throws(() => assertPullRequestMachine(workflow.replace(from, to)), Error, from);
  }
});
