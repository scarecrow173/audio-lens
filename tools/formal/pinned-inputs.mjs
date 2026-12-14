// 既存 matrix の evidence_path はこの commit 内のパス。現行 source とは混ぜない。
// 浅い clone では固定した検査入力のみ。原本照合は全履歴で validate-matrix.mjs --verify-source。
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, posix } from "node:path";

const root = import.meta.dirname;
const revision = "113354b5d4b9b0357f08fcf9808d49f410dda028";
const lock = readFileSync(join(root, "inputs.lock"));
const digest = createHash("sha256").update(lock).digest("hex");
assert.equal(
  digest,
  "a223fdea8927c82579e980cbf9a3d5436ca61fa0cbc48b6e68da78864b488e0e",
  "formal input lock mismatch",
);
const inputs = new Map(Object.entries(JSON.parse(lock)));
const key = (p) => posix.normalize(p.replaceAll("\\", "/")).replace(/\/$/, "");

// 生ログのうち、既存の判定に使う結果行だけをそのまま比較する。
function observations(bytes) {
  return bytes
    .toString("utf8")
    .split(/\r?\n/)
    .filter((line) =>
      /^(VERIFICATION:- |test .*preserve.*float32_classification.* \.\.\. ok$|C[125] .*model: )|Status: FAILURE|original=7f800001 /.test(
        line,
      ),
    );
}

function git(...args) {
  return execFileSync("git", ["--no-lazy-fetch", "--no-replace-objects", ...args], {
    cwd: root,
    maxBuffer: 4 * 1024 * 1024,
  });
}

export function verifySource() {
  for (const [name, entry] of inputs) {
    const oid = git("rev-parse", "--verify", `${revision}:${name}`).toString().trim();
    assert.equal(oid, entry.oid, name);
    if (entry.lines)
      assert.deepEqual(observations(git("cat-file", "blob", oid)), entry.lines, name);
  }
  console.log(`verified ${inputs.size} historical inputs at ${revision}`);
}

export function pinned(name) {
  return inputs.has(key(name));
}

export function bytes(name) {
  const entry = inputs.get(key(name));
  if (!entry) return readFileSync(name);
  if (entry.lines) return Buffer.from(entry.lines.join("\n"));
  assert.ok(entry.file, `no materialized input: ${name}`);
  return readFileSync(join(root, entry.file));
}

for (const [name, entry] of inputs) {
  if (!entry.file) continue;
  const raw = bytes(name);
  const oid = createHash("sha1").update(`blob ${raw.length}\0`).update(raw).digest("hex");
  assert.equal(oid, entry.oid, `changed formal input: ${name}`);
}
