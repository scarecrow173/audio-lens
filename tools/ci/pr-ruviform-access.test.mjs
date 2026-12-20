import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const action =
  "scarecrow173/actions/actions/ruviform-dep-access@eef6c516ba96260b43d04e9ddf339a047ac5e86e";
const title = "Verify locked Ruviform dependency over anonymous HTTPS";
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
    fields(offset("Check out PR merge commit")).includes("          persist-credentials: false"),
    "checkout must not persist credentials",
  );
  assert.deepEqual(
    fields(position),
    [`        uses: ${action}`, "        with:", verify],
    "expected unconditional pinned anonymous access and strict lock validation",
  );
  assert.ok(
    offset("Verify PR merge commit") < position &&
      position < offset("Lint workspace and production GPUI") &&
      position < offset("Link al-desktop with production GPUI"),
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
  assert.throws(() => assertAnonymousLockedAccess(skipped), /unconditional pinned/);

  const mutable = workflow.replace(action, "scarecrow173/actions/actions/ruviform-dep-access@main");
  assert.throws(() => assertAnonymousLockedAccess(mutable), /unconditional pinned/);
});
