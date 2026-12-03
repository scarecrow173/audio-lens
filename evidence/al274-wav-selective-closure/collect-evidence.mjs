// 実走した ledger だけから slice の集約を生成する。未測定は補間しない。

import crypto from "node:crypto";
import fs from "node:fs";

const root = "evidence/al274-wav-selective-closure";
const read = (name) => JSON.parse(fs.readFileSync(`${root}/${name}`, "utf8"));
const context = read("execution-context.json");
for (const [file, expected] of Object.entries(context.files)) {
  const actual = crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
  if (actual !== expected) throw new Error(`検証対象から変更された: ${file}`);
}
const native = read("native-checks.json");
for (const task of ["fmt", "check", "lint", "test", "test-formal"]) {
  const result = native.find((r) => r.task === task);
  if (
    result?.exit_code !== 0 ||
    result.source_sha256 !== context.files["crates/al-media/src/wav.rs"] ||
    result.completed_at < context.started_at
  )
    throw new Error(`最終 native 検証が欠測/失敗/古い: ${task}`);
}
const mutations = read("mutation-ledger.json");
if (
  mutations.length !== 5 ||
  mutations.some((m) => !m.detected || !m.byte_for_byte_revert || m.started_at < context.started_at)
)
  throw new Error("最終 mutation 証跡が不足する");
const groups = [
  "wav-fmt",
  "wav-writer-structure",
  "wav-riff",
  "wav-chunk-scan",
  "wav-range",
  "wav-pcm-layout",
  "avi-strf-audio-declaration",
];
const runs = groups.map((group) => ({ group, ...read(`kani/post-revert/${group}/verdict.json`) }));
for (const run of runs) {
  if (
    run.verdict !== "pass" ||
    !run.details?.length ||
    run.details.some(
      (d) => !d.ok || d.bad || d.timedOut || d.status !== 0 || d.started_at < context.started_at,
    )
  )
    throw new Error(`最終 proof が欠測/失敗/古い: ${run.group}`);
}
const extraPath = `${root}/extra-checks.json`;
const extra = fs.existsSync(extraPath) ? read("extra-checks.json") : [];
const ledger = {
  schema: "al274-wav-selective-closure/v1",
  issue: "Refs #274",
  tested_commit: context.tested_commit,
  sync_commit: context.tested_commit,
  base_commit: context.base_commit,
  files: context.files,
  requirement_state: "Required",
  properties: ["WAV-FMT-005", "WAV-WRITER-009"].map((id) => ({
    id,
    verdict: "Pass",
    assurance: "Property Tested + selective Bounded Exhaustive",
    scope: "scalar/fixed prefix の宣言境界のみ",
  })),
  native,
  mutations,
  kani: runs.map(({ group, verdict, cost_summary }) => ({
    group,
    verdict,
    cost_summary,
    evidence: `kani/post-revert/${group}/verdict.json`,
  })),
  extra_checks: extra,
  residual: [
    "whole-call/end-to-end symbolic proof",
    "dynamic arbitrary length",
    "任意回数 scan/sample loop",
    "data extent/frame alignment の別境界",
    "diagnostics",
    "I/O",
    "allocation",
    "公開 API 全体 no-panic",
  ],
  current_controlled_pack: {
    members: 89,
    verdict: "NotRun",
    elapsed_ms: null,
    reason:
      "当時85 member の controlled pack と別の集合。追加 selective cost から wall time を補間しない",
  },
  independent_review: {
    verdict: "NotRun",
    reason: "単独 worker の指定に従い helper を起動しない。Coordinator のレビューへ引き渡す",
  },
  integration: {
    verdict: "NotRun",
    reason: "merge 後の main SHA の CI 証拠は Coordinator が確認する",
  },
};
fs.writeFileSync(`${root}/ledger.json`, `${JSON.stringify(ledger, null, 2)}\n`);
let md = `# WAV selective formal closure 検証記録

Refs #274。WAV-FMT-005 と WAV-WRITER-009 の Required selective local assurance を閉じる。
Sync Commit / 検証対象: \`${context.tested_commit}\`。取り込み済み main: \`${context.base_commit}\`。
source/runner/mise/Cargo.lock の対応は [execution context](execution-context.json) の SHA256 と生成時に照合する。

## 結果と保証範囲

両 Property は Property Tested + selective Bounded Exhaustive **Pass**。
これは [boundary analysis](boundary-analysis.md) の scalar/fixed prefix の保証である。
production seam の同一性、全入力域、error の優先、公開 parser/writer への接続を self-review した。
Boundary Discipline に従い I/O/diagnostic shell を分離した。
Attack the Premise に従い、初案の frame 除算まで含む境界を元の構造責務へ戻した。
製品の検査、公開 API、error kind/message、I/O 呼出順、出力 bytes は維持する。

whole-call/end-to-end symbolic proof、dynamic arbitrary length、任意回数 scan/sample loop、
diagnostics、I/O、allocation、公開 API 全体 no-panic は Deferred/未証明である。
data extent/frame alignment は従来の WavDataLayout が担う別境界で、本 slice の新規 proof に含めない。
WAV-PCM-CONV-007 overall、MP4/AVI rows、AC14、Issue close は変更しない。

## 正規 native 検証

Windows OS-L1。Rust の通常 build/test では cfg(kani) を含めない。

| command | exit | verdict | raw |
| --- | ---: | --- | --- |
`;
for (const r of native)
  md += `| mise run ${r.task}${["fmt", "test-formal"].includes(r.task) ? "" : " al-media"} | ${r.exit_code} | Pass | [log](${r.log.split("/").at(-1)}) |\n`;
md += `
formal suite は正規 proptest 14 件と WAV deterministic 4 件を実行する。
追加 generated oracle は 0..12 chunks / unknown body 0..7 byte を public decode_wav へ渡し、
両順序、最初の duplicate、missing、unknown skip を比較する。
固定 wire oracle は 5 encoding × 0..3 mono samples の header/backpatch/padding 全 bytes を比較する。

## 復元後 Kani / cost

Windows から既存 runner の Ubuntu WSL2 mirror 経由で実行した。
全行で AL_KANI_TIMEOUT_MS=600000 と AL_KANI_LOG_DIR=${root}/kani/post-revert/<group> を指定する。
command は AL_KANI_HARNESS_GROUP=<group> mise run test-formal-kani。
全 proof で exit 0、raw SUCCESSFUL、timedOut=false、unwinding assertions 有効を確認した。

| group | proofs | verdict | elapsed sum ms | peak RSS KiB | raw |
| --- | ---: | --- | ---: | ---: | --- |
`;
for (const r of runs)
  md += `| ${r.group} | ${r.details.length} | Pass | ${r.cost_summary.total_elapsed_ms} | ${r.cost_summary.max_observed_rss_kb} | [verdict](kani/post-revert/${r.group}/verdict.json) |\n`;
md += `
elapsed は proof process の wall time の合計、peak RSS は GNU time -v の member 別最大値。
初回/復元後の各1回の観測であり、速度比や統計的性能改善は主張しない。
cache は既存 WSL mirror の target を保持し、他 task のホスト負荷がある。
89 member controlled pack の wall time は NotRun/null。既存85 member pack の実測を維持し、追加分と合算して補間しない。

## Able to Fail と復元

command: mise exec -- node ${root}/mutation-check.mjs。
[mutation ledger](mutation-ledger.json) は各 mutation の assertion failure、exit 1、raw FAILED、
元/復元 SHA256 一致と byte-for-byte 比較を保持する。復元後に上記 Kani と native を順に再実行した。

| mutation | 検出した harness | result |
| --- | --- | --- |
`;
for (const m of mutations) md += `| ${m.id} | ${m.harness} | detected + byte-for-byte revert |\n`;
md += `
## 除外した試行

- initial-interrupted-wav-fmt、completion-default-solver、remainder-default-interrupted、remainder-bitwuzla-interrupted は初案の alignment/division 試行を手動中断した Resource Limit / NotRun。runner の raw verdict は fail だが assertion failure 0 件/ERROR であり、製品欠陥や Pass と解釈しない。elapsed/RSS は中断観測で完了 cost へ含めない。
- bitwuzla-completion-counterexample は初案の quotient/product oracle の classification Fail。native replay は Pass。SMT trace の arithmetic 表現に不一致があるが原因は未解決で、solver 不具合と断定しない。[counterexample](kani/completion-counterexample.txt) と [trace excerpt](kani/completion-trace-excerpt.txt) を保持する。最終 proof は元の WAV-FMT structural boundary と既定 solver を使い、除算を保証対象へ追加しない。
- [mutation と重なった native 試行](native-overlapped-mutation/README.md) は最終 verdict から除外した。全 mutation の復元後に再実行した ledger のみ使う。

## 文書・構成チェック

| command | exit | verdict |
| --- | ---: | --- |
`;
for (const r of extra)
  md += `| ${r.command} | ${r.exit_code} | ${r.exit_code === 0 ? "Pass" : "Fail"} |\n`;
md += `
## 残る作業

独立レビューは NotRun。単独 worker 指定に従い helper を起動せず、Coordinator へ引き渡す。
docs index は Coordinator が統合時に整備する。
ローカル検証は変更範囲の検証であり、統合検証は merge 後 main SHA の CI 証拠で別途確認する。
GUI-L2/EXT-L3 はこの pure codec/formal slice には NotApplicable。
macOS/Linux native OS-L1 と全件 legacy lane は本 slice では NotRun。WSL Kani を native 3OS CI の代用にしない。
`;
fs.writeFileSync(`${root}/verification.md`, md);
console.log(`WAV selective evidence: Pass / sync=${context.tested_commit}`);
