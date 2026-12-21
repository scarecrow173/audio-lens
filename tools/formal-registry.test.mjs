import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

const matrix = new URL("./formal/coverage-matrix.json", import.meta.url);
const { harnesses } = JSON.parse(readFileSync(matrix, "utf8"));

// MP4-PCM-EXTRACT-007 C6。長さ18以下の複数位置を扱うグループは単一位置の系列に含めない。
// ランナーとの集合照合は validate-matrix.mjs が行う。ここでは登録の欠落と対応の入替を検出し、
// 実際の証明結果や未証明領域をこの登録検査から推論しない。
function checkTailWindows(rows) {
  for (let n = 19; n <= 64; n++) {
    const group = `mp4-pcm-first-selection-bounded-len${n}`;
    const members = rows.filter((row) => row.rerun_group === group);
    assert.equal(members.length, 1, group);
    const [row] = members;
    assert.equal(row.harness, `mp4_first_pcm_selection_bounded_len${n}_tail_exact`, group);
    assert.deepEqual(row.property_ids, ["MP4-PCM-EXTRACT-007"], group);
    assert.equal(row.requirement_state, "Required", group);
    assert.equal(row.canonical_classification, "canonical local", group);
    assert.equal(row.production_subject, "crates/al-media/src/mp4.rs first_pcm_declaration", group);
    assert.equal(row.assurance_kind, "Bounded Exhaustive", group);
  }
}

test("C6 singleton windows each map to one required first-PCM harness", () => {
  checkTailWindows(harnesses);
});

test("missing, duplicate or remapped rows cannot silently shrink coverage", () => {
  const targets = harnesses.filter((row) =>
    /^mp4-pcm-first-selection-bounded-len(19|[2-5][0-9]|6[0-4])$/.test(row.rerun_group),
  );
  assert.equal(targets.length, 46);
  for (const row of targets) {
    const rest = harnesses.filter((item) => item !== row);
    const reject = (rows) => {
      assert.throws(() => checkTailWindows(rows), {
        code: "ERR_ASSERTION",
        message: new RegExp(`^${row.rerun_group}\\b`),
      });
    };
    reject(rest);
    reject([...harnesses, row]);
    reject([...rest, { ...row, harness: "wrong_harness" }]);
    reject([...rest, { ...row, requirement_state: "Deferred" }]);
  }
});

test("registry works without history; changed observations, inputs or lane assignments fail closed", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "al matrix "));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  for (const path of [
    "tools/formal",
    "tools/run-formal-kani.mjs",
    "crates/al-media/src/wav.rs",
    "crates/al-media/tests/formal_wav.rs",
    "crates/al-media/tests/formal_containers.rs",
    "crates/al-media/tests/pcm_nan_classification.rs",
    "crates/al-media/tests/mp4.rs",
  ]) {
    cpSync(join(import.meta.dirname, "..", path), join(cwd, path), { recursive: true });
  }
  const run = () =>
    spawnSync(process.execPath, ["tools/formal/validate-matrix.mjs"], {
      cwd,
      encoding: "utf8",
    });
  const ok = run();
  assert.equal(ok.status, 0, ok.stderr);
  assert.match(ok.stdout, /canonical=247 local=228 legacy=19/);

  function reject(path, alter, message) {
    const file = join(cwd, "tools/formal", path);
    const original = readFileSync(file, "utf8");
    const changed = alter(original);
    assert.notEqual(changed, original);
    if (changed === null) rmSync(file);
    else writeFileSync(file, changed);
    const result = run();
    writeFileSync(file, original);
    assert.equal(result.status, 1, result.stderr);
    assert.match(result.stderr, message);
  }
  for (const replacement of ["", "VERIFICATION:- FAILED"]) {
    reject(
      "inputs.lock",
      (s) => s.replace("VERIFICATION:- SUCCESSFUL", replacement),
      /formal input lock mismatch/,
    );
  }
  reject("fixtures/wav-fmt.json", () => null, /ENOENT/);
  reject("wav-current/mutation-ledger.json", (s) => s + " ", /WAV ledger digest mismatch/);
  reject("wav-current/native-checks.json", (s) => s + " ", /WAV ledger digest mismatch/);
  reject(
    "wav-current/mutation-ledger.json",
    (s) => s.replace('"byte_for_byte_revert": true', '"byte_for_byte_revert": false'),
    /WAV mutation lacks assertion failure or exact restoration: fmt-duplicate/,
  );
  reject("wav-current/check.txt", () => null, /WAV final native check missing or stale: check/);
  reject("wav-current/test.txt", (s) => s + " ", /WAV final native check missing or stale: test/);
  reject(
    "wav-current/fmt-duplicate/kani-wav_fmt_chunk_role_exact.txt",
    (s) => s.replace("Status: FAILURE", "Status: SUCCESS"),
    /WAV mutation lacks assertion failure or exact restoration: fmt-duplicate/,
  );
  reject(
    "../../crates/al-media/src/wav.rs",
    (s) => s + "\n",
    /WAV mutation lacks assertion failure or exact restoration: fmt-duplicate[\s\S]*WAV final native check missing or stale: fmt/,
  );
  reject("models/c5-index.smt2", (s) => `${s}\n`, /changed formal input/);
  reject(
    "coverage-matrix.json",
    (s) => {
      const copy = JSON.parse(s);
      copy.group_costs["wav-fmt"].evidence_path =
        copy.group_costs["wav-writer-structure"].evidence_path;
      return JSON.stringify(copy);
    },
    /wav-fmt: selected lane/,
  );
});
