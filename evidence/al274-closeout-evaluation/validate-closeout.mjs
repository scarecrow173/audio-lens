// AL#274 closeout evaluation の fail-closed 衛生検査。
// 新規 proof の verdict ではなく、評価台帳が coverage matrix の分類を
// 取り違えていないこと、必要な証跡ファイルがそろうことを確認する。
import fs from "node:fs";
import path from "node:path";

const repo = process.cwd();
const errors = [];

function fail(message) {
  errors.push(message);
}
function exists(file) {
  return fs.existsSync(path.join(repo, file));
}
function readJson(file) {
  if (!exists(file)) {
    fail(`${file} が存在しない`);
    return null;
  }
  return JSON.parse(fs.readFileSync(path.join(repo, file), "utf8"));
}
function readText(file) {
  if (!exists(file)) return "";
  return fs.readFileSync(path.join(repo, file), "utf8");
}

const matrix = readJson("evidence/al274-kani-coverage-matrix/coverage-matrix.json");
const inputs = readJson("evidence/al274-closeout-evaluation/coverage-closeout-inputs.json");
const ledger = readJson("evidence/al274-closeout-evaluation/ledger.json");

for (const file of [
  "evidence/al274-closeout-evaluation/README.md",
  "evidence/al274-closeout-evaluation/acceptance-criteria-matrix.md",
  "evidence/al274-closeout-evaluation/mp4-avi-assurance-assessment.md",
  "evidence/al274-closeout-evaluation/cost-comparison-assessment.md",
  "evidence/al274-closeout-evaluation/closeout-judgment.md",
  "evidence/al274-closeout-evaluation/verification.md",
  "docs/specs/al274-closeout-evaluation.md",
  "docs/designs/al274-closeout-evaluation.md",
  "docs/test-specs/al274-closeout-evaluation.md",
]) {
  if (!exists(file)) fail(`${file} が存在しない`);
}

if (matrix) {
  const counts = matrix.counts;
  if (counts.canonical_harnesses !== 90)
    fail(`canonical harness count mismatch: ${counts.canonical_harnesses}`);
  if (counts.canonical_local !== 71)
    fail(`canonical local count mismatch: ${counts.canonical_local}`);
  if (counts.legacy_inventory !== 19)
    fail(`legacy inventory count mismatch: ${counts.legacy_inventory}`);
  if (counts.properties !== 30) fail(`property count mismatch: ${counts.properties}`);

  const localRows = matrix.harnesses.filter(
    (row) => row.canonical_classification === "canonical local",
  );
  if (localRows.some((row) => row.verdict !== "Pass")) {
    fail("canonical local proof に Pass 以外の row がある");
  }
  if (localRows.some((row) => row.mutation_evidence?.status !== "Pass")) {
    fail("canonical local proof に mutation evidence Pass 以外の row がある");
  }
}

if (matrix && inputs) {
  if (inputs.properties.length !== matrix.properties.length)
    fail("inputs の property 件数が matrix と一致しない");
  const matrixPass = matrix.properties.filter(
    (property) => property.overall_verdict === "Pass",
  ).length;
  const inputPass = inputs.properties.filter(
    (property) => property.overall_verdict === "Pass",
  ).length;
  if (matrixPass !== inputPass) fail("clean Pass 件数が matrix と inputs で不一致");
  const partial = inputs.properties.filter((property) =>
    property.overall_verdict.includes("local proof Pass / Property overall NotRun"),
  );
  if (partial.some((property) => property.overall_verdict === "Pass")) {
    fail("local proof Pass / Property overall NotRun を clean Pass に転用している");
  }
  if (inputs.accepted_residuals.length !== 1) {
    fail(`Accepted residual は1件だけのはず: ${inputs.accepted_residuals.length}`);
  }
  if (!inputs.accepted_residuals[0]?.item.includes("f32 NaN sign/payload/quiet bit")) {
    fail("Accepted residual の対象が f32 NaN sign/payload/quiet bit ではない");
  }
}

if (ledger) {
  if (ledger.schema !== "al274-closeout-evaluation/v1")
    fail(`ledger schema mismatch: ${ledger.schema}`);
  if (ledger.close_ready !== false) fail("現行 evidence では close_ready=false である必要がある");
  for (const id of ["AC7", "AC9", "AC13"]) {
    if (!ledger.blocking_acceptance_criteria?.includes(id))
      fail(`blocking acceptance criterion ${id} がない`);
  }
  if (!Array.isArray(ledger.unsupported_items) || ledger.unsupported_items.length !== 0) {
    fail("Unsupported items は空配列で記録する必要がある");
  }

  const cost = ledger.cost_summary;
  if (cost?.canonical_local_groups !== 30) fail("cost ledger の group 数が 30 ではない");
  if (cost?.canonical_local_verified_proofs !== 71)
    fail("cost ledger の verified proof 数が 71 ではない");
  if (cost?.separate_group_elapsed_seconds_sum !== 1595.759) {
    fail("cost ledger の group elapsed 合計が 1595.759 ではない");
  }
  if (cost?.max_observed_rss_kib !== 3526920) fail("cost ledger の max RSS が 3526920 ではない");
  if (cost?.single_assurance_pack_lane_measured !== false) {
    fail("単一 assurance-pack lane を実測済みと誤記している");
  }

  for (const id of [
    "MP4-TABLE-005",
    "MP4-PCM-EXTRACT-007",
    "AVI-STREAM-002",
    "AVI-MOVI-003",
    "AVI-TIME-004",
    "AVI-PCM-005",
  ]) {
    if (!ledger.mp4_avi_close_blockers?.includes(id)) fail(`MP4/AVI close blocker ${id} がない`);
  }
}

const acceptanceText = readText("evidence/al274-closeout-evaluation/acceptance-criteria-matrix.md");
const mp4AviText = readText("evidence/al274-closeout-evaluation/mp4-avi-assurance-assessment.md");
const costText = readText("evidence/al274-closeout-evaluation/cost-comparison-assessment.md");
const judgmentText = readText("evidence/al274-closeout-evaluation/closeout-judgment.md");
const verificationText = readText("evidence/al274-closeout-evaluation/verification.md");

for (const id of Array.from({ length: 15 }, (_, index) => `AC${index + 1}`)) {
  if (!acceptanceText.includes(`| ${id} |`)) fail(`受入条件照合表に ${id} の行がない`);
}
if (!acceptanceText.includes("一部充足") || !acceptanceText.includes("未充足")) {
  fail("受入条件照合表が一部充足/未充足を区別していない");
}
if (!mp4AviText.includes("local proof Pass / Property overall NotRun")) {
  fail("MP4/AVI assessment が local proof Pass / Property overall NotRun を保持していない");
}
for (const phrase of [
  "1595.759",
  "3526920",
  "単一 assurance-pack lane の実測ではない",
  "一部充足",
]) {
  if (!costText.includes(phrase)) fail(`cost assessment に必要語句がない: ${phrase}`);
}
if (!judgmentText.includes("close できない") || !judgmentText.includes("Accepted residual")) {
  fail("closeout judgment が close 不可または Accepted residual を明示していない");
}
if (
  !verificationText.includes("### NotRun / NotApplicable") ||
  !verificationText.includes("merge 後の main SHA")
) {
  fail("verification.md に NotRun/NotApplicable または統合検証境界の記録がない");
}

if (errors.length > 0) {
  for (const error of errors) console.error(`validate-closeout: FAIL ${error}`);
  process.exit(1);
}
console.log("validate-closeout: PASS inputs and ledger preserve coverage classifications");
