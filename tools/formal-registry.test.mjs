import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const matrix = new URL(
  "../evidence/al274-kani-coverage-matrix/coverage-matrix.json",
  import.meta.url,
);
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
