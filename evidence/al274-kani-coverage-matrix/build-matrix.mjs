// evidence/al274-kani-coverage-matrix の coverage/cost matrix を生成する。
// tools/run-formal-kani.mjs と既存 evidence を read-only で解析し、判断メタデータを
// この evidence directory 内の JSON/Markdown へ固定する。runner や製品コードは変更しない。
import fs from "node:fs";
import path from "node:path";

const repo = process.cwd();
const outDir = "evidence/al274-kani-coverage-matrix";
const mp4TheoremEvidence = "evidence/al274-mp4-arbitrary-length-theorem";
const mp4CopyModelEvidence = "evidence/al274-mp4-c1-c2-arbitrary-theorem";
const mp4TableMapModelEvidence = "evidence/al274-mp4-c1-table-map-arbitrary";
const mp4CallerLoopModelEvidence = "evidence/al274-mp4-c1-caller-loop-induction";
const baseline = "4a1261dd21b77c55e5ee49bdd43edfc1afb98527";
const runnerPath = "tools/run-formal-kani.mjs";
const runner = fs.readFileSync(path.join(repo, runnerPath), "utf8");
const priorMatrixPath = path.join(repo, outDir, "coverage-matrix.json");
const priorMatrix = fs.existsSync(priorMatrixPath)
  ? JSON.parse(fs.readFileSync(priorMatrixPath, "utf8"))
  : null;

function arrayConst(name, seen = new Set()) {
  if (seen.has(name)) throw new Error(`recursive array const ${name}`);
  seen.add(name);
  const m = runner.match(new RegExp(`const ${name} = \\[([\\s\\S]*?)\\];`));
  if (!m) throw new Error(`missing const ${name}`);
  const out = [];
  for (const item of m[1].matchAll(/"([^"]+)"|\.\.\.([A-Z0-9_]+)/g)) {
    if (item[1]) out.push(item[1]);
    else out.push(...arrayConst(item[2], new Set(seen)));
  }
  return out;
}
function groupMembers() {
  const body = runner.match(/const HARNESS_GROUPS = \{([\s\S]*?)\n\};/)?.[1];
  if (!body) throw new Error("missing HARNESS_GROUPS");
  const groups = {};
  for (const m of body.matchAll(/"([^"]+)":\s*([A-Z0-9_]+)/g)) {
    groups[m[1]] = arrayConst(m[2]);
  }
  return groups;
}
const groups = groupMembers();
const harnesses = arrayConst("HARNESSES");
const groupOf = new Map();
for (const [group, members] of Object.entries(groups)) {
  for (const h of members) groupOf.set(h, group);
}
const floatOrderEvidence = "evidence/al274-mp4-pcm-float-order-proof/";
const nanEvidence = "evidence/al274-nan-classification-integration";

const verdictPath = {
  "wav-fmt": "evidence/al274-wav-selective-closure/kani/post-revert/wav-fmt/verdict.json",
  "wav-writer-structure":
    "evidence/al274-wav-selective-closure/kani/post-revert/wav-writer-structure/verdict.json",
  "wav-riff": "evidence/al274-wav-riff-proof/kani-canonical/verdict.json",
  "wav-range": "evidence/al274-proof-redesign/kani/verdict.json",
  "wav-pcm-layout": "evidence/al274-wav-pcm-layout-proof/kani-canonical/verdict.json",
  "wav-pcm-conversion": "evidence/al274-wav-pcm-conversion-proof/kani-canonical/verdict.json",
  "wav-pcm-float-conversion":
    "evidence/al274-wav-float-conversion-proof/kani-canonical/verdict.json",
  "wav-pcm-stream-order": "evidence/al274-wav-pcm-stream-order-proof/kani-post-revert/verdict.json",
  "wav-decode-shape-enum":
    "evidence/al274-wav-decode-shape-enum-proof/kani-post-revert/verdict.json",
  "wav-decode-shape-enum-wide":
    "evidence/al274-wav-decode-shape-enum-wide/kani-post-revert/verdict.json",
  "wav-decode-shape-enum-wider":
    "evidence/al274-wav-decode-shape-enum-wider/kani-post-revert/verdict.json",
  "wav-decode-bounded-length":
    "evidence/al274-wav-decode-bounded-length/kani-post-revert/verdict.json",
  "wav-writer-integer-encode":
    "evidence/al274-wav-writer-integer-encode-proof/kani-canonical/verdict.json",
  "wav-writer-float-encode":
    "evidence/al274-wav-writer-float-encode-proof/kani-canonical/verdict.json",
  "wav-writer-stream-order":
    "evidence/al274-wav-writer-stream-order-proof/kani-post-revert/verdict.json",
  "wav-roundtrip": "evidence/al274-wav-roundtrip-proof/kani-post-revert/verdict.json",
  "wav-chunk-scan": "evidence/al274-chunk-scan-proof/kani/verdict.json",
  "mp4-avi-boundary": "evidence/al274-mp4-avi-proof/kani/verdict.json",
  "mp4-scan": "evidence/al274-mp4-scan-proof/kani/verdict.json",
  "avi-movi-tag": "evidence/al274-avi-movi-tag-proof/kani/verdict.json",
  "avi-movi-composition": "evidence/al274-avi-movi-composition-proof/kani/verdict.json",
  "avi-movi-scan": "evidence/al274-avi-movi-scan-proof/kani/verdict.json",
  "avi-stream-kind": "evidence/al274-avi-stream-kind-proof/kani/verdict.json",
  "avi-strh-declaration": "evidence/al274-avi-strh-declaration-proof/kani/verdict.json",
  "avi-strf-declaration": "evidence/al274-avi-strf-declaration-proof2/kani/verdict.json",
  "avi-strf-audio-declaration": "evidence/al274-avi-strf-audio-proof/kani/verdict.json",
  "format-signature": "evidence/al274-format-signature-proof/kani/verdict.json",
  "avi-strf-capture": "evidence/al274-avi-strf-capture-proof/kani/verdict.json",
  "avi-wb-concatenation": "evidence/al274-avi-wb-concatenation-proof/kani/verdict.json",
  "avi-pcm-integration": "evidence/al274-avi-pcm-conversion-proof/kani/verdict.json",
  "avi-pcm-nan": `${nanEvidence}/kani/post-revert/avi-pcm-nan/verdict.json`,
  "avi-strh-presence": "evidence/al274-avi-strh-presence-proof/avi-strh-presence/verdict.json",
  "avi-clock-start": "evidence/al274-avi-clock-start-proof/avi-clock-start/verdict.json",
  "avi-clock-advance": "evidence/al274-avi-clock-advance-proof/avi-clock-advance/verdict.json",
  "avi-clock-composition": "evidence/al274-avi-clock-composition-proof/post-revert/verdict.json",
  "avi-clock-accumulation":
    "evidence/al274-avi-clock-accumulation-proof/kani-post-revert/verdict.json",
  "mp4-pcm-declaration": "evidence/al274-mp4-pcm-declaration-proof/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection":
    "evidence/al274-mp4-pcm-first-selection-proof/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection-len3":
    "evidence/al274-mp4-pcm-first-selection-len3/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection-bounded-len":
    "evidence/al274-mp4-pcm-first-selection-bounded-len/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection-bounded-len6":
    "evidence/al274-mp4-pcm-first-selection-bounded-len6/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection-bounded-len8":
    "evidence/al274-mp4-pcm-first-selection-bounded-len8/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection-bounded-len12":
    "evidence/al274-mp4-pcm-first-selection-bounded-len12/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection-bounded-len16":
    "evidence/al274-mp4-pcm-first-selection-bounded-len16/kani-post-revert/verdict.json",
  "mp4-pcm-first-selection-bounded-len18":
    "evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len18/verdict.json",
  "mp4-pcm-first-selection-bounded-len19":
    "evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len19/verdict.json",
  "mp4-pcm-first-selection-bounded-len20":
    "evidence/al274-mp4-pcm-first-selection-bounded-len20/kani-post-revert-len20/verdict.json",
  "mp4-pcm-first-selection-bounded-len21":
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/kani-post-revert-len21/verdict.json",
  "mp4-pcm-first-selection-bounded-len22":
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/kani-post-revert-len22/verdict.json",
  "mp4-pcm-first-selection-bounded-len23":
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/kani-post-revert-len23/verdict.json",
  "mp4-pcm-first-selection-bounded-len24":
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/kani-post-revert-len24/verdict.json",
  "mp4-pcm-first-selection-bounded-len25":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len25/verdict.json",
  "mp4-pcm-first-selection-bounded-len26":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len26/verdict.json",
  "mp4-pcm-first-selection-bounded-len27":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len27/verdict.json",
  "mp4-pcm-first-selection-bounded-len28":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len28/verdict.json",
  "mp4-pcm-first-selection-bounded-len29":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len29/verdict.json",
  "mp4-pcm-first-selection-bounded-len30":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len30/verdict.json",
  "mp4-pcm-first-selection-bounded-len31":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len31/verdict.json",
  "mp4-pcm-first-selection-bounded-len32":
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/kani-post-revert-len32/verdict.json",
  "mp4-pcm-first-selection-bounded-len33":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len33/verdict.json",
  "mp4-pcm-first-selection-bounded-len34":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len34/verdict.json",
  "mp4-pcm-first-selection-bounded-len35":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len35/verdict.json",
  "mp4-pcm-first-selection-bounded-len36":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len36/verdict.json",
  "mp4-pcm-first-selection-bounded-len37":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len37/verdict.json",
  "mp4-pcm-first-selection-bounded-len38":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len38/verdict.json",
  "mp4-pcm-first-selection-bounded-len39":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len39/verdict.json",
  "mp4-pcm-first-selection-bounded-len40":
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/kani-post-revert-len40/verdict.json",
  "mp4-pcm-first-selection-bounded-len41":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len41/verdict.json",
  "mp4-pcm-first-selection-bounded-len42":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len42/verdict.json",
  "mp4-pcm-first-selection-bounded-len43":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len43/verdict.json",
  "mp4-pcm-first-selection-bounded-len44":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len44/verdict.json",
  "mp4-pcm-first-selection-bounded-len45":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len45/verdict.json",
  "mp4-pcm-first-selection-bounded-len46":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len46/verdict.json",
  "mp4-pcm-first-selection-bounded-len47":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len47/verdict.json",
  "mp4-pcm-first-selection-bounded-len48":
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/kani-post-revert-len48/verdict.json",
  "mp4-pcm-first-selection-bounded-len49":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len49/verdict.json",
  "mp4-pcm-first-selection-bounded-len50":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len50/verdict.json",
  "mp4-pcm-first-selection-bounded-len51":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len51/verdict.json",
  "mp4-pcm-first-selection-bounded-len52":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len52/verdict.json",
  "mp4-pcm-first-selection-bounded-len53":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len53/verdict.json",
  "mp4-pcm-first-selection-bounded-len54":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len54/verdict.json",
  "mp4-pcm-first-selection-bounded-len55":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len55/verdict.json",
  "mp4-pcm-first-selection-bounded-len56":
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/kani-post-revert-len56/verdict.json",
  "mp4-pcm-first-selection-bounded-len57":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len57/verdict.json",
  "mp4-pcm-first-selection-bounded-len58":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len58/verdict.json",
  "mp4-pcm-first-selection-bounded-len59":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len59/verdict.json",
  "mp4-pcm-first-selection-bounded-len60":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len60/verdict.json",
  "mp4-pcm-first-selection-bounded-len61":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len61/verdict.json",
  "mp4-pcm-first-selection-bounded-len62":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len62/verdict.json",
  "mp4-pcm-first-selection-bounded-len63":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len63/verdict.json",
  "mp4-pcm-first-selection-bounded-len64":
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/kani-post-revert-len64/verdict.json",
  "mp4-pcm-track-inclusion":
    "evidence/al274-mp4-pcm-track-inclusion-proof/kani-post-revert/verdict.json",
  "mp4-pcm-connection":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-pcm-connection/verdict.json",
  "mp4-c1-production-seam":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-production-seam/verdict.json",
  "mp4-c1-chunk-loop":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-chunk-loop/verdict.json",
  "mp4-c1-size-exhaustion":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-size-exhaustion/verdict.json",
  "mp4-c1-caller-loop":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-caller-loop/verdict.json",
  "mp4-c1-caller-success":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-caller-success/verdict.json",
  "mp4-c1-arbitrary-caller":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-arbitrary-caller/verdict.json",
  "mp4-c1-caller-adapter":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-caller-adapter/verdict.json",
  "mp4-c1-spc2-outer-seam":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-spc2-outer-seam/verdict.json",
  "mp4-table-chunk-map":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-table-chunk-map/verdict.json",
  "mp4-table-time": "evidence/al274-mp4-finite-shape-cost/regressions/mp4-table-time/verdict.json",
  "mp4-table-finite-shape":
    "evidence/al274-mp4-finite-shape-cost/regressions/mp4-table-finite-shape/verdict.json",
  "mp4-pcm-extraction": "evidence/al274-mp4-pcm-extraction-proof/kani-post-revert/verdict.json",
  "mp4-pcm-stream-copy": "evidence/al274-mp4-pcm-stream-copy-proof/kani-post-revert/verdict.json",
  "mp4-pcm-decode": `${floatOrderEvidence}kani-post-revert/verdict.json`,
  "mp4-pcm-decode-shape-enum":
    "evidence/al274-mp4-pcm-decode-shape-enum-proof/kani-post-revert/verdict.json",
  "mp4-pcm-decode-shape-enum-wide":
    "evidence/al274-mp4-pcm-decode-shape-enum-wide/kani-post-revert/verdict.json",
  "mp4-pcm-decode-error": "evidence/al274-mp4-pcm-decode-error-wide/kani-post-revert/verdict.json",
  "mp4-pcm-float-conversion":
    "evidence/al274-mp4-pcm-float-conversion-proof/recheck-main-45f5c1d/kani-canonical/verdict.json",
};
const costByHarness = new Map();
const groupCost = {};
for (const [group, p] of Object.entries(verdictPath)) {
  const j = JSON.parse(fs.readFileSync(path.join(repo, p), "utf8"));
  const details = j.details ?? [];
  for (const d of details) {
    costByHarness.set(d.harness, {
      verdict: d.ok ? "Pass" : d.bad ? "Fail" : "NotRun",
      raw_result: d.ok
        ? "VERIFICATION:- SUCCESSFUL"
        : d.bad
          ? "VERIFICATION:- FAILED"
          : "incomplete",
      elapsed_ms: d.elapsed_ms ?? null,
      max_rss_kb: d.max_rss_kb ?? null,
      timed_out: Boolean(d.timedOut),
      evidence_path: p,
    });
  }
  groupCost[group] = {
    verdict: j.verdict,
    selected_proofs: j.cost_summary?.selected_proofs ?? details.length,
    verified_proofs: j.cost_summary?.verified_proofs ?? details.filter((d) => d.ok).length,
    total_elapsed_ms:
      j.cost_summary?.total_elapsed_ms ?? details.reduce((a, d) => a + (d.elapsed_ms ?? 0), 0),
    max_observed_rss_kb:
      j.cost_summary?.max_observed_rss_kb ?? Math.max(...details.map((d) => d.max_rss_kb ?? 0)),
    rss_measured_proofs:
      j.cost_summary?.rss_measured_proofs ??
      details.filter((d) => typeof d.max_rss_kb === "number").length,
    evidence_path: p,
    lane:
      group === "wav-riff" ||
      group === "wav-pcm-conversion" ||
      group === "wav-writer-integer-encode" ||
      group === "wav-writer-float-encode" ||
      group === "mp4-pcm-float-conversion"
        ? "post-revert-canonical"
        : p.includes("post-revert")
          ? "post-revert"
          : p.includes("canonical-entrypoint")
            ? "canonical-entrypoint"
            : "canonical-or-final",
  };
}

const common = {
  requirement_state: "Required",
  verdict: "Pass",
  assurance_kind: "Bounded Exhaustive",
  assurance_target: "implementation",
  mutation_evidence: {
    status: "Pass",
    summary:
      "対象 ownership を壊す一時 mutation が VERIFICATION:- FAILED で検出され、byte-for-byte revert 後に正規 lane が Pass した。",
  },
  cost_comparability: "comparable-within-group",
};
function meta(
  propertyIds,
  productionSubject,
  inputStateDomain,
  bound,
  assumeStub,
  split,
  connection,
  unproven,
  evidenceDir,
  mutationSummary,
) {
  return {
    property_ids: propertyIds,
    production_subject: productionSubject,
    input_state_domain: inputStateDomain,
    bound,
    assume_stub: assumeStub,
    boundary_split: { Harness: split[0], "Input Domain": split[1], Boundary: split[2] },
    connection_conditions: connection,
    unproven_scope: unproven,
    evidence_dir: evidenceDir,
    mutation_evidence: { status: "Pass", summary: mutationSummary, evidence_path: evidenceDir },
  };
}
const groupMeta = {
  "wav-fmt": meta(
    ["WAV-FMT-005"],
    "crates/al-media/src/wav.rs wav_chunk_role / waveformatex_declaration_fields / wav_required_chunks",
    "全 tag [u8;4]・presence bool・body length u64、全 fmt prefix [u8;16]・data offset/length u64",
    "反復なし。16 byte prefix と scalar state。unwind 45 は固定 copy/標準ライブラリ処理のみ",
    "assume/stub なし。既定 solver。I/O/alloc/diagnostic は境界外",
    [
      "role / required chunks の責務別 2 proof",
      "full scalar domain。入力分割なし",
      "production 判定・presence・固定 prefix fields のみ",
    ],
    "wav_layout が実 tag/body length/Option presence を role へ渡し、成功後だけ格納して required chunks へ渡す。両順序・missing・duplicate・優先・unknown skip は generated/native parser oracle で補完。任意回数 scan の合成は未証明",
    [
      "data extent/frame alignment は既存 WavDataLayout の別境界",
      "whole-call/end-to-end symbolic proof",
      "dynamic arbitrary length / 任意回数 scan",
      "diagnostics",
      "I/O",
      "allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-selective-closure/",
    "production duplicate/completion mutation を Kani が検出し byte-for-byte revert 後に再実行。mutation-ledger.json を参照",
  ),
  "wav-writer-structure": meta(
    ["WAV-WRITER-009"],
    "crates/al-media/src/wav.rs WavWriterHeader::new/bytes / WavWriterFinish::new",
    "全 5 encoding variant、全 channels u16 / sample rate u32、全 data length u64",
    "反復なし。固定 44 byte header と scalar finish。unwind 45 は固定 byte copy のみ",
    "selector <5 は公開 enum の全 variant の表現。stub なし",
    [
      "parameter/header と finish/padding の 2 proof",
      "全 enum variant・scalar domain",
      "production parameter/header/finish 計算。I/O shell は含まない",
    ],
    "WavWriter が header slice を従来と同じ write 順で出力し、finish plan を patch offset 4/40 と pad write へ渡す。固定 native wire oracle が接続を補完。writer whole-call は未証明",
    [
      "whole-call/end-to-end symbolic proof",
      "dynamic arbitrary length / sample loop",
      "PCM conversion / round-trip / interleaving",
      "diagnostics",
      "I/O",
      "allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-selective-closure/",
    "production header/size/padding mutation を Kani が検出し byte-for-byte revert 後に再実行。mutation-ledger.json を参照",
  ),
  "wav-riff": meta(
    ["WAV-RIFF-002"],
    "crates/al-media/src/wav.rs riff_size_matches_file_len",
    "full u32 RIFF size と full u64 file length。input narrowing や representative value への分割なし",
    "反復なし。u32/u64 scalar arithmetic のみ",
    "assume・stub なし。fmt/alloc/IO stub なし",
    [
      "valid/invalid exact complement の 1 harness",
      "full u32 size × full u64 file length",
      "production pure helper のみ。signature/read/seek/chunk scan/fmt/data/PCM/diagnostic shell を除外",
    ],
    "wav_layout が signature 確認後に同じ helper を呼び、error kind/message を変えないこと",
    [
      "signature/read/seek",
      "chunk scan",
      "fmt/data chunk semantics",
      "PCM decode",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-riff-proof/",
    "subtraction offset を 8 から 7 へ壊す production mutation を proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に再 Pass。",
  ),
  "wav-range": meta(
    ["WAV-RANGE-008"],
    "crates/al-media/src/wav.rs WavDataLayout::range_plan",
    "constructor-admitted WAV data layout 全体と full u64 public frame index。valid は start/frame_count/tail の exact constructive decomposition、invalid は exact complement",
    "反復なし。data extent は RIFF file length boundary 内",
    "assume は constructor invariant と exact reparameterization。input narrowing・fmt/alloc/IO stub なし",
    [
      "valid/invalid exact complement の 2 harness",
      "full u64 frame index と constructor-admitted layout",
      "production pure helper のみ。I/O・PCM・diagnostic shell を除外",
    ],
    "read_wav_range が range_plan の事前条件を満たし、byte offset/len/end をそのまま使うこと",
    [
      "I/O short read",
      "allocation",
      "PCM decode",
      "diagnostic formatting",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-proof-redesign/",
    "byte_len の乗算を加算へ壊す mutation を valid proof が検出。",
  ),
  "wav-chunk-scan": meta(
    ["WAV-CHUNK-003", "WAV-SCAN-004"],
    "wav_chunk_step / wav_scan_position",
    "boundary は full u64 offset/file_len と full u32 size。scan は file_len>=12 の constructor precondition と高々 3 valid chunk の finite model",
    "scan は高々 3 valid chunk。4 valid chunk 以上は未証明",
    "boundary は input narrowing なし。scan の file_len>=12 は exact constructor precondition。stub なし",
    [
      "single-step boundary と finite scan composition",
      "full scalar size/offset。scan length だけ bounded",
      "production scan position/boundary helper。tag semantic・fmt/data・I/O を除外",
    ],
    "wav_layout が scan position helper と boundary helper を呼び、offset 計算を複製しないこと",
    [
      "4 valid chunk 以上",
      "無制限 scan termination",
      "大きな chunk 数",
      "未知 chunk semantic",
      "I/O/allocation/PCM/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-chunk-scan-proof/",
    "pad omission と progress removal mutation が対応 proof で検出された。",
  ),
  "wav-pcm-layout": meta(
    ["WAV-PCM-LAYOUT-006"],
    "crates/al-media/src/wav.rs validate_wav_sample_layout",
    "full u16 format_tag/bits_per_sample/channels/block_align と full u32 sample_rate/byte_rate の scalar domain。input narrowing や representative value への分割なし",
    "反復なし。fixed scalar validation のみ",
    "assume・stub なし。fmt/alloc/IO stub なし",
    [
      "supported/unsupported/malformed exact complement の 1 harness",
      "full u16/u16/u16/u32/u32/u16 scalar domain",
      "production scalar validation helper のみ。data length/frame alignment/PCM conversion/Vec/chunk scan/parser shell を除外",
    ],
    "sample_layout が同じ helper を呼び、decode_samples/decode_waveformatex/decoder 経路が同じ契約を使い、error kind/message/precedence を変えないこと",
    [
      "data length/frame alignment",
      "PCM byte-to-f64 conversion",
      "Vec decode/allocation",
      "chunk scan/parser integration",
      "diagnostic formatting",
      "I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-pcm-layout-proof/",
    "byte_rate equality comparison を反転する production mutation を proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に再 Pass。",
  ),
  "wav-pcm-conversion": meta(
    ["WAV-PCM-CONV-007"],
    "decode_wav_pcm_u8_sample / decode_wav_pcm_s16_sample / decode_wav_pcm_s24_sample / decode_wav_pcm_s32_sample",
    "u8 は full u8、s16/s24/s32 は fixed symbolic little-endian byte storage [u8;2]/[u8;3]/[u8;4] の全 bit pattern。input narrowing や representative value への分割なし",
    "width ごとの fixed byte storage。oracle の bit/weight loop は unwind 9。dynamic Vec/sample loop/frame interleaving/float conversion/writer encode は含まない",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "width別 conversion exactness の 4 harness",
      "fixed byte width ごとの全 bit pattern。assume/input narrowing なし",
      "production scalar integer conversion seam。layout/frame alignment/Vec/float/writer/parser shell を除外",
    ],
    "decode_samples の integer arm が width ごとの同じ production helper を呼び、layout validation、frame alignment、error kind/message、sample format/codec 名を変えないこと",
    [
      "writer encode clamp/round/cast",
      "data length/frame alignment",
      "frame interleaving/sample loop ordering",
      "dynamic Vec decode/任意長 stream",
      "chunk scan/parser integration",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-pcm-conversion-proof/",
    "24-bit sign extension を除去する production mutation を width24 proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に 4/4 が再 Pass。",
  ),
  "wav-pcm-float-conversion": meta(
    ["WAV-PCM-CONV-007"],
    "decode_wav_pcm_f32_sample / decode_wav_pcm_f64_sample",
    "f32/f64 は fixed symbolic little-endian byte storage [u8;4]/[u8;8] の全 bit pattern。input narrowing や representative value への分割なし。f32 NaN 入力は NaN classification のみ主張し、NaN payload/sign の exact bit は Rust semantics 上の保証外",
    "width ごとの fixed byte storage。f32 oracle の leading-bit loop は unwind 24。dynamic Vec/sample loop/frame interleaving/integer conversion/writer encode は含まない",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "float width別 conversion exactness/classification の 2 harness",
      "fixed byte width ごとの全 bit pattern。assume/input narrowing なし",
      "production scalar float conversion seam。layout/frame alignment/Vec/integer/writer/parser shell を除外",
    ],
    "decode_samples の float arm が width ごとの同じ production helper を呼び、layout validation、frame alignment、error kind/message、sample format/codec 名を変えないこと",
    [
      "f32 NaN payload/sign の exact bit 保存",
      "writer encode clamp/round/cast",
      "data length/frame alignment",
      "frame interleaving/sample loop ordering",
      "dynamic Vec decode/任意長 stream",
      "chunk scan/parser integration",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-float-conversion-proof/",
    "f32 little-endian byte order を反転する production mutation を float32 proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に 2/2 が再 Pass。",
  ),
  "wav-pcm-stream-order": meta(
    ["WAV-PCM-CONV-007"],
    "decode_samples / sample_layout / validate_wav_sample_layout / decode_wav_pcm_*_sample",
    "固定 stereo（channels=2）2 frame（4 samples）の symbolic PCM stream。data は最大 32 byte の alphabet byte（8 値）列、fmt は 6 layout の受理済み固定宣言。input narrowing なし",
    "4 sample の chunks_exact loop と oracle 照合 loop。oracle 内 bit loop は width 依存（整数/u64 wire は unwind 10、f32 widen oracle は unwind 24）。任意長 stream・任意 channel/frame 数・全 bit pattern domain は含まない",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "decode_samples stream-order の 6 layout harness",
      "各 layout で stereo 2 frame の alphabet byte domain。frame 境界（block_align 倍数）違反の mid-frame 拒否を含む",
      "production decode_samples 合成 seam。scalar per-sample 変換は wav-pcm-conversion/wav-pcm-float-conversion が所有",
    ],
    "decode_wav/read_wav_range → decoded() → decode_samples の呼び出し経路が同じ production seam を使い、layout validation、frame alignment、error kind/message、sample format/codec 名を変えないこと",
    [
      "任意 channel/frame 数・任意長 stream への一般化",
      "data byte の全 256 値 domain（alphabet 8 値に限定）",
      "fmt field の symbolic 化・不正 layout",
      "chunk scan/parser integration whole-call",
      "writer encode/round-trip",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-pcm-stream-order-proof/",
    "decode_samples の s16 dispatch byte order を [raw[0], raw[1]] から [raw[1], raw[0]] へ反転する production mutation を width16 proof が VERIFICATION:- FAILED（assertion failed: samples[i].to_bits() == bits）で検出。byte-for-byte revert 後に 6/6 が再 Pass。",
  ),
  "wav-decode-shape-enum": meta(
    ["WAV-PCM-CONV-007"],
    "decode_samples / sample_layout / validate_wav_sample_layout / decode_wav_pcm_*_sample",
    "channels{1,2,3,4} × frames{1,2,3,4} の bounded shape grid を layout-major に 12 proof（6 supported layout × shape 群 {le3: (1,1)(1,2)(2,1)(1,3)(3,1)・eq4: (1,4)(4,1)}、各々 concrete fmt で decode。(2,2) は wav-pcm-stream-order が所有) + fault proof（3ch frames1 の奇数 block_align=3×width で全 6 layout の 1 byte truncate mid-frame 拒否、accept 側は width* le3/eq4 proof が同一 domain で所有）。fmt は全て concrete（tag/bits/channels/frames/sample_rate=48000）、block_align/byte_rate は整合導出。data は 32 byte・8 値 alphabet を channels×frames×width（最大 32 byte）で slice",
    "decode_samples の sample_layout→is_multiple_of(block_align)→chunks_exact→width/tag dispatch→Vec 組立。shape proof は 1 proof あたり 1 layout の concrete decode を shape ごとに直列に呼び、per-sample bit・sample_format/codec・samples.len()=channels×frames を照合。fault proof は block_align=3×width の奇数 frame サイズで 1 byte truncate の mid-frame 拒否を照合（reason は &'static str のため exact 照合可能、unwind 32 で memcmp 25 byte をカバー）。unwind は proof ごとに 24..=32。当初の shape-major 8 proof（1 proof が全 6 layout を直列 decode）は channels×frames=4 で peak RSS 約 8.4 GiB・channels×frames=2 で約 5.5 GiB と 4 GiB 予算を超過したため、layout-major の 1 layout×shape 群分割へ転換した。fmt 全 bit pattern・unsupported fmt の decode_samples 統合拒否・channels×frames>4 の shape・channels≥5・frames≥5・任意長 stream・symbolic fmt field・全 byte domain を含まない。symbolic fmt field（channels/sample_rate を含む）は is_multiple_of の symbolic block_align 除数により 600 秒 budget 超過を 5 構成で実測し、unsupported fmt の decode_samples 統合は `into_media_error` の format!-構築 String reason が solver budget を超えることを 2 構成（2 variant 合算・variant 分割後の単独）で実測したため、本 slice では concrete supported shape 列挙へ転換した",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "decode_samples shape enum の 13 harness",
      "shape proof は 6 layout × 2 shape 群（le3: channels×frames≤3 の 5 shape、eq4: channels×frames=4 の (1,4)(4,1) 2 shape）の受理と per-sample bit・sample_format/codec を照合。(2,2) は stream-order group が所有。fault proof は奇数 block_align の mid-frame 拒否を照合（full 受理は shape proof が所有）",
      "production decode_samples 合成 seam。scalar per-sample 変換は wav-pcm-conversion/wav-pcm-float-conversion、stereo 2 frame の stream-order は wav-pcm-stream-order が所有",
    ],
    "sample_layout/validate_wav_sample_layout の error 優先順位（supported→zero→align→rate→mid-frame）と MediaError variant/reason 写像、decode_wav/read_wav_range→decoded()→decode_samples の呼び出し経路が同じ production seam を使い、sample_format/codec・frame alignment・error kind/message を変えないこと",
    [
      "fmt 全 bit pattern・unsupported fmt の decode_samples 統合拒否（format! 構築 reason が solver budget 超過を実測）・channels×frames>4 の shape・channels≥5・frames≥5・任意長 stream・symbolic fmt field への一般化",
      "data byte の全 256 値 domain（alphabet 8 値に限定）",
      "decode_wav/read_wav_range の parser whole-call integration",
      "writer encode/round-trip",
      "dynamic Vec growth/allocation 一般・I/O・diagnostics",
      "f32 NaN の符号・payload・quiet bit 同一性",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-decode-shape-enum-proof/",
    "decode_samples の s16 dispatch byte order を [raw[0], raw[1]] から [raw[1], raw[0]] へ反転する production mutation を width16 の le3/eq4 両 proof が VERIFICATION:- FAILED（s16 sample の bit 不一致）で検出。他 layout の proof は dispatch arm が無変更のため Pass のまま。byte-for-byte revert 後に 13/13 が再 Pass。",
  ),
  "wav-decode-shape-enum-wide": meta(
    ["WAV-PCM-CONV-007"],
    "decode_samples / sample_layout / validate_wav_sample_layout / decode_wav_pcm_*_sample",
    "channels×frames∈{5,6} の bounded shape 列挙 wide 群 6 shape {(1,5)(5,1)(1,6)(6,1)(2,3)(3,2)} を layout-major に 6 proof（6 supported layout × 同一 wide shape 群、各々 concrete fmt で decode）。fmt は全て concrete（tag/bits/channels/frames/sample_rate=48000）、block_align=channels×width・byte_rate=48000×block_align を整合導出（block_align≤48・byte_rate≤2,304,000 で u16/u32 に収まる）。data は 8 値 alphabet の symbolic byte 列で、layout 0..=4（width≤4）は 24 byte storage・layout 5（width8）は 48 byte storage を channels×frames×width（最大 24/48 byte）で slice",
    "decode_samples の sample_layout→is_multiple_of(block_align)→chunks_exact→width/tag dispatch→Vec 組立。shape proof は 1 proof あたり 1 layout の concrete decode を wide 6 shape ごとに直列に呼び、per-sample bit・sample_format/codec・samples.len()=channels×frames を照合。unwind は proof ごとに 24（支配的 loop は f32 widen oracle の 22 反復 bit loop、shape 反復 6・sample 反復 ≤6 より深くない）。channels×frames>6 の shape・channels≥7・frames≥7・product>6 内部形状・任意長 stream・symbolic fmt field・全 byte domain・mid-frame 拒否の任意 shape 網羅を含まない。既存 shape enum group と同じく symbolic fmt field は is_multiple_of の symbolic block_align 除数により 600 秒 budget 超過を実測済み、unsupported fmt の decode_samples 統合拒否は format!-構築 String reason が solver budget 超過を実測済みのため concrete supported shape 列挙に限定する",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "decode_samples shape enum wide 群の 6 harness",
      "shape proof は 6 layout × wide 6 shape（channels×frames∈{5,6}）の受理と per-sample bit・sample_format/codec を照合。product≤4 の shape は wav-decode-shape-enum（(2,2) は wav-pcm-stream-order）が所有し、合併で channels≤6・frames≤6・channels×frames≤6 の全 14 (channels,frames) 組を網羅する",
      "production decode_samples 合成 seam。scalar per-sample 変換は wav-pcm-conversion/wav-pcm-float-conversion、stereo 2 frame の stream-order は wav-pcm-stream-order、mid-frame fault は wav-decode-shape-enum が所有",
    ],
    "sample_layout/validate_wav_sample_layout の error 優先順位（supported→zero→align→rate→mid-frame）と MediaError variant/reason 写像、decode_wav/read_wav_range→decoded()→decode_samples の呼び出し経路が同じ production seam を使い、sample_format/codec・frame alignment・error kind/message を変えないこと",
    [
      "channels×frames>6 の shape・channels≥7・frames≥7・product>6 内部形状（(2,4)(3,3)(4,2) 等）への一般化",
      "fmt 全 bit pattern・unsupported fmt の decode_samples 統合拒否（format! 構築 reason が solver budget 超過を実測）・symbolic fmt field（is_multiple_of の symbolic block_align 除数で solver timeout を実測）・symbolic data length への一般化",
      "data byte の全 256 値 domain（alphabet 8 値に限定）",
      "wide shape における mid-frame/truncate 拒否の個別網羅（fault proof は 3ch frames1 奇数 block_align の 1 byte truncate のみを所有）",
      "decode_wav/read_wav_range の parser whole-call integration",
      "writer encode/round-trip",
      "dynamic Vec growth/allocation 一般・I/O・diagnostics",
      "f32 NaN の符号・payload・quiet bit 同一性",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-decode-shape-enum-wide/",
    "decode_samples の s16 dispatch byte order を [raw[0], raw[1]] から [raw[1], raw[0]] へ反転する production mutation を wide domain（channels×frames∈{5,6}・最大 6 sample）の width16 proof が VERIFICATION:- FAILED（s16 sample の bit 不一致）で検出。width8/24/32・float32/64 の 5 proof は当該 dispatch arm を通らないため Pass のまま。byte-for-byte revert 後に 6/6 が再 Pass。",
  ),
  "wav-decode-shape-enum-wider": meta(
    ["WAV-PCM-CONV-007"],
    "decode_samples / sample_layout / validate_wav_sample_layout / decode_wav_pcm_*_sample",
    "channels×frames∈{7,8} の bounded shape 列挙 wider 群 6 shape {(1,7)(7,1)(1,8)(8,1)(2,4)(4,2)} を layout-major に 6 proof（6 supported layout × 同一 wider shape 群、各々 concrete fmt で decode）。fmt は全て concrete（tag/bits/channels/frames/sample_rate=48000）、block_align=channels×width・byte_rate=48000×block_align を整合導出（block_align≤64・byte_rate≤3,072,000 で u16/u32 に収まる）。data は 8 値 alphabet の symbolic byte 列で、layout 0..=4（width≤4）は 32 byte storage・layout 5（width8）は 64 byte storage を channels×frames×width（最大 32/64 byte）で slice",
    "decode_samples の sample_layout→is_multiple_of(block_align)→chunks_exact→width/tag dispatch→Vec 組立。shape proof は 1 proof あたり 1 layout の concrete decode を wider 6 shape ごとに直列に呼び、per-sample bit・sample_format/codec・samples.len()=channels×frames を照合。unwind は proof ごとに 24（支配的 loop は f32 widen oracle の 22 反復 bit loop、shape 反復 6・sample 反復 ≤8 より深くない）。channels×frames>8 の shape・channels≥9・frames≥9・product>8 内部形状・任意長 stream・symbolic fmt field・全 byte domain・mid-frame 拒否の任意 shape 網羅を含まない。既存 shape enum group と同じく symbolic fmt field は is_multiple_of の symbolic block_align 除数により 600 秒 budget 超過を実測済み、unsupported fmt の decode_samples 統合拒否は format!-構築 String reason が solver budget 超過を実測済みのため concrete supported shape 列挙に限定する",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "decode_samples shape enum wider 群の 6 harness",
      "shape proof は 6 layout × wider 6 shape（channels×frames∈{7,8}）の受理と per-sample bit・sample_format/codec を照合。product≤4 の shape は wav-decode-shape-enum（(2,2) は wav-pcm-stream-order）、product 5..=6 の shape は wav-decode-shape-enum-wide が所有し、合併で channels×frames≤8 の全 20 (channels,frames) 組を網羅する（product≤6 の 14 組 + product 7..=8 の 6 組）",
      "production decode_samples 合成 seam。scalar per-sample 変換は wav-pcm-conversion/wav-pcm-float-conversion、stereo 2 frame の stream-order は wav-pcm-stream-order、mid-frame fault は wav-decode-shape-enum が所有",
    ],
    "sample_layout/validate_wav_sample_layout の error 優先順位（supported→zero→align→rate→mid-frame）と MediaError variant/reason 写像、decode_wav/read_wav_range→decoded()→decode_samples の呼び出し経路が同じ production seam を使い、sample_format/codec・frame alignment・error kind/message を変えないこと",
    [
      "channels×frames>8 の shape・channels≥9・frames≥9・product>8 内部形状（(3,3)(2,5)(5,2)(2,6)(6,2)(3,4)(4,3) 等）への一般化",
      "fmt 全 bit pattern・unsupported fmt の decode_samples 統合拒否（format! 構築 reason が solver budget 超過を実測）・symbolic fmt field（is_multiple_of の symbolic block_align 除数で solver timeout を実測）・symbolic data length への一般化",
      "data byte の全 256 値 domain（alphabet 8 値に限定）",
      "wider shape における mid-frame/truncate 拒否の個別網羅（fault proof は 3ch frames1 奇数 block_align の 1 byte truncate のみを所有）",
      "decode_wav/read_wav_range の parser whole-call integration",
      "writer encode/round-trip",
      "dynamic Vec growth/allocation 一般・I/O・diagnostics",
      "f32 NaN の符号・payload・quiet bit 同一性",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-decode-shape-enum-wider/",
    "decode_samples の s16 dispatch byte order を [raw[0], raw[1]] から [raw[1], raw[0]] へ反転する production mutation を wider domain（channels×frames∈{7,8}・最大 8 sample）の width16 proof が VERIFICATION:- FAILED（s16 sample の bit 不一致）で検出。width8/24/32・float32/64 の 5 proof は当該 dispatch arm を通らないため Pass のまま。byte-for-byte revert 後に 6/6 が再 Pass。",
  ),
  "wav-decode-bounded-length": meta(
    ["WAV-PCM-CONV-007"],
    "decode_samples / sample_layout / validate_wav_sample_layout",
    'channels{1,2,3} × 全 6 supported layout の 18 組合せで、frame_bytes=channels×width に対し len=frame_bytes+1（frame boundary 直後の最小非整列長・storage bound 内）の concrete len について decode_samples が Malformed "data chunk ends mid-frame" を返すことを照合。frame_bytes=1 は拒否長を持たず early return で除外（assume(false) が逐次 path 全体を poison するため）。data content は reject path が payload を読まないため concrete zero。symbolic bounded len（kani::any % (storage.len()+1) + assume(len%frame_bytes!=0)）は symbolic slice offset の solver cost で 4GiB 超過を実測し infeasible として concrete 代表長へ縮退。mono Ok-path（symbolic bounded sample count の decode）は K=12→10→9 の canary で 600s timeout・RSS 最大約 29GB を実測し、per-width storage 縮小でも 26GB@4min に達したため measured-infeasible として本 group から除外',
    "decode_samples の sample_layout→is_multiple_of(block_align)→early return。reject-path は Vec 確保・decode loop の手前で early return するため unwind 40 で Pass（18 組合せ逐次・concrete 長のため約 20〜44s/約 0.7GB）。Ok-path の symbolic count→symbolic Vec len→symbolic trip decode→symbolic-count oracle 照合は budget 超過を実測",
    "assume は len%frame_bytes!=0 のみ（拒否 domain への限定・concrete 値では定数畳み込み）。stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "wav-decode-bounded-length group の 1 harness（reject-path）",
      "reject-path は channels{1,2,3}×6 layout で frame_bytes∈{w,2w,3w} の非整列長（len=frame_bytes+1 の concrete 代表値・frame_bytes=1 は拒否長を持たず除外）が mid-frame Malformed を返すことを照合する。shape enum fault proof の 1 byte truncate 1 case を concrete 代表長の 17 case へ拡張するが、任意長・symbolic len 全域は measured-infeasible で未証明。Ok-path 側の coverage は shape enum（channels×frames≤8）と stream-order（stereo 2 frame）が所有",
      "production decode_samples 合成 seam。scalar per-sample 変換は wav-pcm-conversion/wav-pcm-float-conversion、stream-order は wav-pcm-stream-order、bounded shape 列挙は wav-decode-shape-enum/wide/wider が所有",
    ],
    "sample_layout/validate_wav_sample_layout の error 優先順位（supported→zero→align→rate→mid-frame）と MediaError variant/reason 写像、decode_wav/read_wav_range→decoded()→decode_samples の呼び出し経路が同じ production seam を使い、sample_format/codec・frame alignment・error kind/message を変えないこと",
    [
      "mono Ok-path の symbolic bounded sample count decode（count∈[0,K]）— K=12/10/9 canary で width24 が 600s timeout（RSS 約 22〜29GB 実測）、K=9 per-width storage でも width8 が 556886ms・約26GiB で未完了 exit。measured-infeasible",
      "channels≥2 の arbitrary length Ok-path（block_align≥2w の受理→decode 合成）",
      "channels×frames>8 の shape・channels≥9・frames≥9・product>8 内部形状への一般化（shape enum band の residual）",
      "fmt 全 bit pattern・unsupported fmt の decode_samples 統合拒否（format! 構築 reason が solver budget 超過を実測）・symbolic fmt field（is_multiple_of の symbolic block_align 除数で solver timeout を実測）",
      "reject-path の symbolic bounded length 全域（len∈[0,storage.len()] の任意非整列長）— symbolic slice offset の solver cost で 4GiB 超過を実測し、concrete 代表長（frame_bytes+1）へ縮退。frame_bytes=1 は拒否長を存在しないため対象外",
      "data byte の内容 domain 全般（proof は concrete zero storage を使い、reject path は payload byte を読まないため内容は検証対象外。任意 byte 値・symbolic content は未証明）",
      "decode_wav/read_wav_range の parser whole-call integration",
      "writer encode/round-trip",
      "dynamic Vec growth/allocation 一般・I/O・diagnostics",
      "f32 NaN の符号・payload・quiet bit 同一性",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-decode-bounded-length/",
    "decode_samples の frame alignment guard の除数を frame_bytes から 1 へ変異させる production mutation（is_multiple_of が恒真となり mid-frame 拒否が消える）を reject proof が VERIFICATION:- FAILED（expect_err が Ok を受け取り panic）で検出。byte-for-byte revert 後に再 Pass。",
  ),
  "wav-writer-integer-encode": meta(
    ["WAV-PCM-CONV-007"],
    "encode_pcm_s16 / encode_pcm_s24 / encode_pcm_s32",
    "native-scale f64 の全 2^64 bit pattern。NaN は 0、±Inf は対応する飽和端点、±0 と subnormal は 0。有限値の half-away rounding・幅別 clamp・two's complement little-endian byte 列を独立 oracle と厳密照合",
    "1 sample、固定 2/3/4 byte 出力。oracle は無反復。Vec/sample loop、frame interleaving、float writer を除外",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "writer integer encode の width 別 3 harness",
      "各 width で f64 全 bit pattern。入力分割なし",
      "production scalar integer encode seam。writer parameter/header/backpatch/padding と writer/reader round-trip 全体を除外",
    ],
    "WavWriter::write_samples → WavEncoding::encode_sample の整数分岐 → 同じ固定長 helper。Vec への連結は native regression で確認し、形式 proof は scalar byte 列に限る",
    [
      "float writer encode と NaN payload/sign",
      "WAV-WRITER-009 parameter/header/backpatch/padding",
      "frame interleaving/Vec/sample loop",
      "writer/reader round-trip 全体",
      "parser integration/diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-writer-integer-encode-proof/",
    "S24 の 4 byte 中の取得位置を下位 3 byte から上位 3 byte に変え、width24 proof の byte/weight equality が VERIFICATION:- FAILED。width16/32 は Pass、byte-for-byte revert 後 3/3 Pass。",
  ),
  "wav-writer-float-encode": meta(
    ["WAV-PCM-CONV-007"],
    "encode_pcm_f32 / encode_pcm_f64",
    "各 width で native-scale f64 の全 2^64 bit pattern。Float64 は局所ワイヤ同一性、Float32 は非 NaN の ties-to-even・overflow・subnormal・符号付きゼロの正確な出力と NaN 分類",
    "1 sample、固定 4/8 byte 出力。oracle は無反復",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "writer float encode の width 別 2 harness",
      "各 width で全 f64 bit pattern。入力分割なし",
      "production scalar float encode seam。Vec/sample loop と I/O を除外",
    ],
    "WavWriter::write_samples → WavEncoding::encode_sample の Float32 / Float64 分岐 → 同じ固定長 helper。接続と出力レイアウトは変更せず、形式 proof は scalar byte 列に限る",
    [
      "Float32 NaN の符号・ペイロード・quiet bit",
      "writer 全体の NaN ビット保存",
      "WAV-WRITER-009 parameter/header/backpatch/padding",
      "frame interleaving/Vec/sample loop",
      "writer/reader round-trip 合成",
      "parser integration/diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-writer-float-encode-proof/",
    "両 width の byte 順反転を対応する proof が VERIFICATION:- FAILED で検出。byte-for-byte 復元後の正規 lane は 2/2 Pass。",
  ),
  "wav-writer-stream-order": meta(
    ["WAV-PCM-CONV-007"],
    "WavWriter::new/write_samples/finish → WavEncoding::encode_sample → encode_pcm_s16/s24/s32/f32/f64",
    "固定 stereo（channels=2）2 frame（4 samples）の symbolic f64。各 sample は全 2^64 bit pattern。sample_rate=48000 固定、encoding は proof ごとに 5 variant の 1 つ。writer backend は io::Cursor<Vec<u8>>。2 回の write_samples 呼び出しで [s0,s1]→[s2,s3] を分割。input narrowing なし",
    "write_samples の sample loop 2 呼び出し・verify loop 4 回。unwind 16。header 44 byte + data 8..32 byte の固定小出力。任意長 stream・任意 channel/frame 数・parameter error 経路・pad byte 経路を含まない",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "writer encode stream-order の encoding 別 5 harness",
      "各 encoding で stereo 2 frame の全 f64 bit pattern domain。f32 NaN は分類のみ",
      "production WavWriter 合成 seam（header write・sample loop・Vec 連結・data_len 累積・finish backpatch）。scalar per-sample 変換は wav-writer-integer-encode/wav-writer-float-encode が所有",
    ],
    "WavWriter::write_samples → WavEncoding::encode_sample の分岐が同じ production scalar helper を呼び、出力 byte 列の position i が sample i の期待 wire byte と一致すること。decode 側 stream-order・writer parameter/header 単体・round-trip 合成を変えないこと",
    [
      "任意 channel/frame 数・任意長 sample 列・任意長 stream への一般化",
      "write_samples の is_multiple_of error 経路・WavWriter::new parameter error・finish の size limit error・pad byte 経路",
      "W: Write+Seek の Cursor 以外の backend・seek/write error 伝播",
      "dynamic Vec growth/allocation 一般・I/O・diagnostics",
      "writer/reader round-trip 合成・parser integration whole-call",
      "f32 NaN の符号・payload・quiet bit 同一性",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-wav-writer-stream-order-proof/",
    "write_samples の sample loop を samples.iter().rev() へ反転する production mutation を全 5 proof が VERIFICATION:- FAILED（position 対応の wire byte 不一致）で検出。byte-for-byte revert 後に 5/5 が再 Pass。",
  ),
  "wav-roundtrip": meta(
    ["WAV-ROUNDTRIP-010"],
    "WavWriter::new/write_samples/finish → RIFF/WAVE byte 列 → decode_wav（wav_layout/parse_fmt/WavDataLayout/body slice/decode_samples/decoded）",
    "固定 stereo（channels=2）の symbolic f64。s16/s24/s32/f32 は 2 frame（4 samples）、f64 は 1 frame（2 samples、600 秒 budget 収束のため bound 縮小）。各 sample は全 2^64 bit pattern。sample_rate=48000 固定、encoding は proof ごとに 5 variant の 1 つ。writer/reader backend は io::Cursor<Vec<u8>>/io::Cursor<&[u8]>。input narrowing なし",
    "wav_layout chunk loop 3 iteration・decode_samples 2-4 sample・verify loop 2-4 回・write chunks loop 1-2 回。unwind 16。header 44 byte + data 16..32 byte の固定小 stream。任意長 stream・任意 channel/frame 数・parameter error 経路・pad byte 経路を含まない",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "writer→reader round-trip の encoding 別 5 harness",
      "s16/s24/s32/f32 は stereo 2 frame、f64 は stereo 1 frame の全 f64 bit pattern domain。f32/f64 NaN は分類のみ",
      "production decode_wav 合成 seam（RIFF signature/riff_size/chunk walk/fmt parse/data layout/body slice/decoded field 写像）。encode 側 stream-order・decode 側 stream-order・scalar helper は各 group が所有",
    ],
    "WavWriter::write_samples → WavEncoding::encode_sample → encode_pcm_* の出力が、decode_wav の parser plumbing を通って DecodedAudio の metadata（channels/sample_rate/bits_per_sample/sample_format/codec/frames）と samples[i] の f64 bit pattern を、入力 bit pattern に対する独立 oracle の期待復号値と一致させること。任意長・任意 channel/frame 数・error 経路・公開無変換転送 API・parser whole-call を変えないこと",
    [
      "任意 channel/frame 数・任意長 sample 列・任意長 stream への一般化",
      "f64 の stereo 2 frame（4 samples）domain（256 symbolic bit が 600 秒 budget を超過。stereo 1 frame は Pass）",
      "write_samples の is_multiple_of error 経路・WavWriter::new parameter error・finish の size limit error・pad byte 経路",
      "W: Write+Seek の Cursor 以外の backend・seek/write error 伝播",
      "reader 方向の任意 byte 列入力（corruption/partial/unknown chunk 順序）",
      "dynamic Vec growth/allocation 一般・I/O・diagnostics",
      "公開無変換転送 API（transparent same-format transfer）の存在と接続",
      "parser integration whole-call・公開 API 全体 no-panic",
      "f32/f64 NaN の符号・payload・quiet bit 同一性（NaN 入力は分類のみ断言）",
      "PcmU8/PcmS8 writer",
    ],
    "evidence/al274-wav-roundtrip-proof/",
    "decode_wav の body slice を data_end-1 へ狭める production mutation を全 5 proof が VERIFICATION:- FAILED（decode_wav が valid writer 出力を data chunk ends mid-frame で拒否）で検出。byte-for-byte revert 後に 5/5 が再 Pass。",
  ),
  "mp4-avi-boundary": meta(
    ["MP4-BOX-002", "AVI-CHUNK-001"],
    "mp4_box_boundary_step / avi_chunk_step",
    "MP4 は full u64 at/limit・full u32 size32・full u64 largesize。AVI は full u64 offset/region_len・full u32 size",
    "single-step total correctness。largesize は size32==1 でだけ観測される exact reparameterization",
    "input narrowing assume・stub なし",
    [
      "MP4/AVI 2 harness",
      "full scalar numeric domain",
      "1 box/chunk boundary helper。tag semantic・Vec・I/O を除外",
    ],
    "box_header と Chunks::next が同じ boundary helper を呼ぶこと",
    [
      "box/chunk semantic",
      "nested LIST/OpenDML/idx1",
      "sample table",
      "PCM/video decode",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-avi-proof/",
    "MP4 size0 off-by-one と AVI pad omission が対応 proof で検出された。",
  ),
  "mp4-scan": meta(
    ["MP4-SCAN-003"],
    "mp4_scan_position / mp4_box_scan_next_offset",
    "start<=end の full u64 region と高々 4 回分の size32/largesize 列。terminal/invalid まで高々 3 valid box",
    "small scan model は 3 valid box まで。4 valid box 以上は未証明",
    "start<=end は caller invariant。input narrowing assume・stub なし",
    [
      "finite unrolled scan model 1 harness",
      "box header 値列は full scalar、列長だけ bounded",
      "production scan transition helper。tag 解釈・Vec 収集を除外",
    ],
    "top-level/nested scan が scan position/next-offset helperを共有すること",
    [
      "4 valid box 以上",
      "深い nesting",
      "box semantic",
      "Vec accumulation",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-scan-proof/",
    "next_offset を body_end-1 へ壊す mutation を検出。",
  ),
  "mp4-table-chunk-map": meta(
    ["MP4-TABLE-005"],
    "chunk_samples / append_chunk_samples / build_chunk_map",
    "validation は chunk 0..3・stsc entry 0..2・first_chunk 0..5・spc 0..4・sd 0..2。materialization は (spc,sizes.len) (1,0),(1,1),(2,1),(2,2)、full u32 size・full u64 offset。end-to-end は empty/single/count mismatch",
    "fixed structural split。multi-chunk end-to-end、spc 3/4、sizes 3..4、3 件以上 sample、4+ chunk、3+ stsc entry は未証明",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "validation/helper/end-to-end composition の 14 harness",
      "table length/chunk/shape を structural split。sample size/offset は full scalar",
      "production table arithmetic seams。stts/ctts・parser integration・PCM extraction を除外",
    ],
    "build_chunk_map が append_chunk_samples を chunk 単位で使い、parser が build_chunk_map を通ること",
    [
      "stts/ctts time accumulation",
      "multi-chunk end-to-end materialization",
      "spc 3/4",
      "sizes 3..4",
      "3 件以上 sample",
      "full integer table",
      "parser integration",
      "PCM extraction/conversion",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-table-chunk-map-proof/",
    "append_chunk_samples の checked_add overflow rejection を wrapping_add へ壊す mutation を 4 件の ownership proof が検出。",
  ),
  "mp4-table-time": meta(
    ["MP4-TABLE-005"],
    "dts_series / cts_series / pts_series",
    "stts/ctts は 4 entry・counts [0,2,1,3] の fixed shape。DTS/CTS value は full i64 internal superdomain。PTS は同長 3 sample の full i64 入力",
    "run entry 数と count 列だけ固定。値域と overflow complement は full scalar",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "DTS/CTS expansion と PTS composition の 3 harness",
      "run table length/count shape を finite representative に限定し、時間値は full scalar",
      "production time accumulation seam。parser whole-call・PCM extraction を除外",
    ],
    "parser が stts/ctts/stsz count 一致を保証し、pts_series を production timing path から呼ぶこと",
    [
      "任意長 run table/full integer table",
      "5+ run entry/sample を含む任意 shape",
      "parser integration whole-call symbolic proof",
      "PCM extraction/conversion",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-table-residual-proof/",
    "DTS accumulation の checked_add を wrapping_add へ壊す mutation を time proof が検出。",
  ),
  "mp4-table-finite-shape": meta(
    ["MP4-TABLE-005"],
    "chunk_samples / append_chunk_samples / build_chunk_map",
    "stsc 3 entry・4 chunk fixed assignment、spc/sizes.len (3,3),(3,4),(4,3),(4,4) の append は size/offset/sd full scalar。end-to-end 5 sample の size/offset は u8 bounded scalar",
    "fixed structural shape。end-to-end の scalar width は u8 bounded。full integer table・任意長へ拡張しない",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "stsc expansion 1 + append shapes 4 + multi-chunk end-to-end 1 の 6 harness",
      "entry/chunk/sample 数と assignment を fixed representative に限定。append seam は size/offset 値を full scalar、composition seamは u8 bounded scalar に限定",
      "production table arithmetic seams。stsd correspondence・parser integration・PCM extraction を除外",
    ],
    "build_chunk_map が chunk_samples/append_chunk_samples を production path で使い、decode_mp4 が同じ table validation/extraction path を通ること",
    [
      "stsc first/spc の全 integer combination",
      "5+ entry/chunk/sample",
      "spc 5+ と sizes len 5+",
      "任意長/full integer table",
      "parser integration whole-call symbolic proof",
      "PCM extraction/conversion",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-finite-shape-cost/",
    "append_chunk_samples の intra-chunk cursor base を壊す mutation を finite-shape target proof が検出。",
  ),
  "mp4-pcm-declaration": meta(
    ["MP4-PCM-DECL-006"],
    "pcm_layout / pcm_sample_width_value / pcm_supported_width / first_pcm_declaration",
    "fixed scalar sound-entry declaration。full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC",
    "反復なし。fixed scalar matrix",
    "input narrowing assume・stub なし。Option presence bit は exact reparameterization",
    [
      "classification/capability の 2 harness",
      "fixed scalar declaration domain",
      "production declaration/capability seam。sample table/payload/parser integration を除外",
    ],
    "pcm_tracks と最初の extraction selection が first_pcm_declaration を共有すること",
    [
      "parser integration",
      "sample table",
      "PCM extraction/conversion",
      "payload semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-declaration-proof/",
    "integer PCM 24-bit width を 3 byte から 2 byte へ壊す mutationを capability proof が検出。",
  ),
  "mp4-pcm-first-selection": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 2 件の sound entry。各 entry は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain",
    "entry 数は 2 に固定し、scan/fourcc 比較は unwind 5。len3 以降と任意長 Vec は含まない",
    "input narrowing assume・stub なし。Option presence bit は exact reparameterization",
    [
      "fixed 2-entry first-match/skip-first/no-match complement の 1 harness",
      "2 entry × fixed scalar declaration domain。unsupported capability も declaration selection から外さないことを確認",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有し、parser oracle が実 decode_mp4 の multi-description/track fallback/secondary observation/corruption classification を確認すること",
    [
      "len4 以降の sample description scan",
      "任意長 Vec/dynamic entry count",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-proof/",
    "first PCM scan が先頭 entry を skip する production mutation を selection proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-len3": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 3 件の sound entry。各 entry は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain",
    "entry 数は 3 に固定し、scan/fourcc 比較は unwind 6。len4 以降と任意長 Vec は含まない",
    "input narrowing assume・stub なし。Option presence bit は exact reparameterization",
    [
      "fixed 3-entry first-match/skip-first/skip-first-two/no-match complement の 1 harness",
      "3 entry × fixed scalar declaration domain。scan order と stop rule のみを検査",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有し、len3 parser oracle が実 decode_mp4 の description-index 3 payload選択と first decoded track固定を確認すること",
    [
      "len4 以降の sample description scan",
      "任意長 Vec/dynamic entry count",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-len3/",
    "first PCM scan を先頭 2 entryへ制限する production mutation を len3 selection proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 4 entry の sound entry 配列の任意 prefix。各 entry は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は u8 剰余の exact reparameterization で 0..=4",
    "prefix 長は 0..=4 の symbolic length で scan 高々 4 iteration。長さ 5 以上と任意長 Vec は含まない。unwind 10 は scan/oracle loop/fourcc 比較を覆う structural bound",
    "input narrowing assume・stub なし。長さは剰余による exact reparameterization。Option presence bit も exact reparameterization",
    [
      "bounded-length first-match/stop-rule/no-match complement の 1 harness",
      "長さ 0..=4 × 4 entry fixed scalar declaration domain。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3 parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない",
    [
      "長さ 5 以降の sample description scan",
      "任意長 Vec/dynamic entry count",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len/",
    "first PCM scan を先頭 3 entryへ制限する production mutation を bounded-length selection proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len6": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 6 entry の sound entry 配列の任意 prefix。各 entry は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は u8 剰余の exact reparameterization で 0..=6",
    "prefix 長は 0..=6 の symbolic length で scan 高々 6 iteration。長さ 7 以上と任意長 Vec/動的 Vec 表現は含まない。unwind 14 は scan/oracle loop/fourcc 比較を覆う structural bound",
    "input narrowing assume・stub なし。長さは剰余による exact reparameterization。Option presence bit も exact reparameterization",
    [
      "bounded-length-6 first-match/stop-rule/no-match complement の 1 harness",
      "長さ 0..=6 × 6 entry fixed scalar declaration domain。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない",
    [
      "長さ 7 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len6/",
    "first PCM scan を先頭 5 entryへ制限する production mutation を bounded-length-6 selection proof が VERIFICATION:- FAILED で検出（bounded-len proof の prefix 0..=4 では検出不能な len6 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len8": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 8 entry の sound entry 配列の任意 prefix。各 entry は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は u8 剰余の exact reparameterization で 0..=8",
    "prefix 長は 0..=8 の symbolic length で scan 高々 8 iteration。長さ 9 以上と任意長 Vec/動的 Vec 表現は含まない。unwind 18 は scan/oracle loop/fourcc 比較を覆う structural bound",
    "input narrowing assume・stub なし。長さは剰余による exact reparameterization。Option presence bit も exact reparameterization",
    [
      "bounded-length-8 first-match/stop-rule/no-match complement の 1 harness",
      "長さ 0..=8 × 8 entry fixed scalar declaration domain。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない",
    [
      "長さ 9 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len8/",
    "first PCM scan を先頭 7 entryへ制限する production mutation を bounded-length-8 selection proof が VERIFICATION:- FAILED で検出（bounded-len6 proof の prefix 0..=6 では検出不能な len8 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len12": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 12 entry の sound entry 配列の任意 prefix。positions 0..=7 は concrete な非 PCM filler entry、positions 8..=11 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は `9 + u8 % 4` の exact reparameterization で 9..=12（len ≤ 8 は bounded-length-8 proof の分担領域）",
    "prefix 長は 9..=12 の symbolic length で scan 高々 12 iteration。first-match position 8..=11 と scan iteration 9..=12 の tail window。長さ 13 以上と任意長 Vec/動的 Vec 表現は含まない。unwind 15 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは剰余による exact reparameterization。Option presence bit も exact reparameterization",
    [
      "bounded-length-12 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 9..=12 × positions 8..=11 symbolic / 0..=7 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 8 と position 0..=7 の witness は bounded-length-8 proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 proof との union は固定 12 entry 配列の任意 prefix（長さ 0..=12）の全振る舞いを覆う",
    [
      "長さ 13 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len12/",
    "first PCM scan を先頭 8 entryへ制限する production mutation を bounded-length-12 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len8 proof では検出不能な len 9..=12 × positions 8..=11 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len16": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 16 entry の sound entry 配列の任意 prefix。positions 0..=11 は concrete な非 PCM filler entry、positions 12..=15 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は `13 + u8 % 4` の exact reparameterization で 13..=16（len ≤ 12 は bounded-length-8 / bounded-length-12 tail-window proof の分担領域）",
    "prefix 長は 13..=16 の symbolic length で scan 高々 16 iteration。first-match position 12..=15 と scan iteration 13..=16 の tail window。長さ 17 以上と任意長 Vec/動的 Vec 表現は含まない。unwind 19 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは剰余による exact reparameterization。Option presence bit も exact reparameterization",
    [
      "bounded-length-16 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 13..=16 × positions 12..=15 symbolic / 0..=11 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 12 と position 0..=11 の witness は bounded-length-8 / bounded-length-12 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window proof との union は固定 16 entry 配列の任意 prefix（長さ 0..=16）の全振る舞いを覆う",
    [
      "長さ 17 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len16/",
    "first PCM scan を先頭 12 entryへ制限する production mutation を bounded-length-16 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len8 / bounded-len12-tail proof では検出不能な len 13..=16 × positions 12..=15 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len18": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 18 entry の sound entry 配列の prefix 長 17..=18。positions 0..=15 は concrete な非 PCM filler entry、positions 16..=17 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は `17 + u8 % 2` の exact reparameterization で 17..=18（len ≤ 16 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window proof の分担領域）",
    "prefix 長は 17..=18 の symbolic length で scan 高々 18 iteration。first-match position 16..=17 と scan iteration 17..=18 の tail window。長さ 19 以上と任意長 Vec/動的 Vec 表現は含まない。unwind 21 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは剰余による exact reparameterization。Option presence bit も exact reparameterization",
    [
      "bounded-length-18 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 17..=18 × positions 16..=17 symbolic / 0..=15 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 16 と position 0..=15 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window proof との union は固定 18 entry 配列の任意 prefix（長さ 0..=18）の全振る舞いを覆う",
    [
      "長さ 19 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len20/",
    "first PCM scan を先頭 16 entryへ制限する production mutation を bounded-length-18 / bounded-length-19 / bounded-length-20 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len16-tail proof では検出不能な len 17..=20 × positions 16..=19 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len19": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 19 entry の sound entry 配列の prefix 長 19。positions 0..=17 は concrete な非 PCM filler entry、position 18 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 19 の singleton domain（len ≤ 18 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window proof の分担領域）",
    "prefix 長は 19 の singleton length で scan 高々 19 iteration。first-match position 18 と scan iteration 19 の frontier。長さ 20 以上と任意長 Vec/動的 Vec 表現は含まない。len 20 で first-match position 18 の入力は scan が position 18 で止まるため本 proof の len 19 witness と同じ出力を与える。unwind 22 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-19 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 19 × position 18 symbolic / 0..=17 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 18 と position 0..=17 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window proof との union は固定 19 entry 配列の任意 prefix（長さ 0..=19）の全振る舞いを覆う",
    [
      "長さ 20 以降の sample description scan（bounded-length-20 tail-window proof が len 20 を担当）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len20/",
    "first PCM scan を先頭 16 entryへ制限する production mutation を bounded-length-18 / bounded-length-19 / bounded-length-20 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len16-tail proof では検出不能な len 17..=20 × positions 16..=19 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len20": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 20 entry の sound entry 配列の prefix 長 20。positions 0..=18 は concrete な非 PCM filler entry、position 19 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 20 の singleton domain（len ≤ 19 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window proof の分担領域）",
    "prefix 長は 20 の singleton length で scan 高々 20 iteration。first-match position 19 と scan iteration 20 の frontier。長さ 21 以上と任意長 Vec/動的 Vec 表現は含まない。len 20 で first-match position 18 の入力は scan が position 18 で止まるため bounded-length-19 tail-window proof の len 19 witness と同じ出力を与える。unwind 23 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-20 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 20 × position 19 symbolic / 0..=18 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 19 と position 0..=18 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window proof との union は固定 20 entry 配列の任意 prefix（長さ 0..=20）の全振る舞いを覆う",
    [
      "長さ 21 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len20/",
    "first PCM scan を先頭 16 entryへ制限する production mutation を bounded-length-18 / bounded-length-19 / bounded-length-20 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len16-tail proof では検出不能な len 17..=20 × positions 16..=19 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len21": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 21 entry の sound entry 配列の prefix 長 21。positions 0..=19 は concrete な非 PCM filler entry、position 20 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 21 の singleton domain（len ≤ 20 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window proof の分担領域）",
    "prefix 長は 21 の singleton length で scan 高々 21 iteration。first-match position 20 と scan iteration 21 の frontier。長さ 22 以上と任意長 Vec/動的 Vec 表現は含まない。len 21 で first-match position 19 の入力は scan が position 19 で止まるため bounded-length-20 tail-window proof の len 20 witness と同じ出力を与える。unwind 24 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-21 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 21 × position 20 symbolic / 0..=19 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 20 と position 0..=19 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window proof との union は固定 21 entry 配列の任意 prefix（長さ 0..=21）の全振る舞いを覆う",
    [
      "長さ 22 以降の sample description scan（bounded-length-22 / bounded-length-23 / bounded-length-24 / bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 22..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/",
    "first PCM scan を先頭 20 entryへ制限する production mutation を bounded-length-21 / bounded-length-22 / bounded-length-23 / bounded-length-24 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len20-tail proof では検出不能な len 21..=24 × positions 20..=23 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len22": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 22 entry の sound entry 配列の prefix 長 22。positions 0..=20 は concrete な非 PCM filler entry、position 21 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 22 の singleton domain（len ≤ 21 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window proof の分担領域）",
    "prefix 長は 22 の singleton length で scan 高々 22 iteration。first-match position 21 と scan iteration 22 の frontier。長さ 23 以上と任意長 Vec/動的 Vec 表現は含まない。len 22 で first-match position 20 の入力は scan が position 20 で止まるため bounded-length-21 tail-window proof の len 21 witness と同じ出力を与える。unwind 25 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-22 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 22 × position 21 symbolic / 0..=20 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 21 と position 0..=20 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window proof との union は固定 22 entry 配列の任意 prefix（長さ 0..=22）の全振る舞いを覆う",
    [
      "長さ 23 以降の sample description scan（bounded-length-23 / bounded-length-24 / bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 23..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/",
    "first PCM scan を先頭 20 entryへ制限する production mutation を bounded-length-21 / bounded-length-22 / bounded-length-23 / bounded-length-24 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len20-tail proof では検出不能な len 21..=24 × positions 20..=23 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len23": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 23 entry の sound entry 配列の prefix 長 23。positions 0..=21 は concrete な非 PCM filler entry、position 22 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 23 の singleton domain（len ≤ 22 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window proof の分担領域）",
    "prefix 長は 23 の singleton length で scan 高々 23 iteration。first-match position 22 と scan iteration 23 の frontier。長さ 24 以上と任意長 Vec/動的 Vec 表現は含まない。len 23 で first-match position 21 の入力は scan が position 21 で止まるため bounded-length-22 tail-window proof の len 22 witness と同じ出力を与える。unwind 26 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-23 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 23 × position 22 symbolic / 0..=21 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 22 と position 0..=21 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window proof との union は固定 23 entry 配列の任意 prefix（長さ 0..=23）の全振る舞いを覆う",
    [
      "長さ 24 以降の sample description scan（bounded-length-24 / bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 24..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/",
    "first PCM scan を先頭 20 entryへ制限する production mutation を bounded-length-21 / bounded-length-22 / bounded-length-23 / bounded-length-24 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len20-tail proof では検出不能な len 21..=24 × positions 20..=23 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len24": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 24 entry の sound entry 配列の prefix 長 24。positions 0..=22 は concrete な非 PCM filler entry、position 23 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 24 の singleton domain（len ≤ 23 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window proof の分担領域）",
    "prefix 長は 24 の singleton length で scan 高々 24 iteration。first-match position 23 と scan iteration 24 の frontier。長さ 25 以上と任意長 Vec/動的 Vec 表現は含まない。len 24 で first-match position 22 の入力は scan が position 22 で止まるため bounded-length-23 tail-window proof の len 23 witness と同じ出力を与える。unwind 27 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-24 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 24 × position 23 symbolic / 0..=22 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 23 と position 0..=22 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window proof との union は固定 24 entry 配列の任意 prefix（長さ 0..=24）の全振る舞いを覆う",
    [
      "長さ 25 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len24/",
    "first PCM scan を先頭 20 entryへ制限する production mutation を bounded-length-21 / bounded-length-22 / bounded-length-23 / bounded-length-24 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len20-tail proof では検出不能な len 21..=24 × positions 20..=23 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len25": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 25 entry の sound entry 配列の prefix 長 25。positions 0..=23 は concrete な非 PCM filler entry、position 24 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 25 の singleton domain（len ≤ 24 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window proof の分担領域）",
    "prefix 長は 25 の singleton length で scan 高々 25 iteration。first-match position 24 と scan iteration 25 の frontier。長さ 26 以上と任意長 Vec/動的 Vec 表現は含まない。len 25 で first-match position 23 の入力は scan が position 23 で止まるため bounded-length-24 tail-window proof の len 24 witness と同じ出力を与える。unwind 28 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-25 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 25 × position 24 symbolic / 0..=23 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 24 と position 0..=23 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window proof との union は固定 25 entry 配列の任意 prefix（長さ 0..=25）の全振る舞いを覆う",
    [
      "長さ 26 以降の sample description scan（bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 26..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len26": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 26 entry の sound entry 配列の prefix 長 26。positions 0..=24 は concrete な非 PCM filler entry、position 25 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 26 の singleton domain（len ≤ 25 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window proof の分担領域）",
    "prefix 長は 26 の singleton length で scan 高々 26 iteration。first-match position 25 と scan iteration 26 の frontier。長さ 27 以上と任意長 Vec/動的 Vec 表現は含まない。len 26 で first-match position 24 の入力は scan が position 24 で止まるため bounded-length-25 tail-window proof の len 25 witness と同じ出力を与える。unwind 29 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-26 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 26 × position 25 symbolic / 0..=24 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 25 と position 0..=24 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window proof との union は固定 26 entry 配列の任意 prefix（長さ 0..=26）の全振る舞いを覆う",
    [
      "長さ 27 以降の sample description scan（bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 27..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len27": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 27 entry の sound entry 配列の prefix 長 27。positions 0..=25 は concrete な非 PCM filler entry、position 26 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 27 の singleton domain（len ≤ 26 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window proof の分担領域）",
    "prefix 長は 27 の singleton length で scan 高々 27 iteration。first-match position 26 と scan iteration 27 の frontier。長さ 28 以上と任意長 Vec/動的 Vec 表現は含まない。len 27 で first-match position 25 の入力は scan が position 25 で止まるため bounded-length-26 tail-window proof の len 26 witness と同じ出力を与える。unwind 30 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-27 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 27 × position 26 symbolic / 0..=25 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 26 と position 0..=25 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window proof との union は固定 27 entry 配列の任意 prefix（長さ 0..=27）の全振る舞いを覆う",
    [
      "長さ 28 以降の sample description scan（bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 28..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len28": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 28 entry の sound entry 配列の prefix 長 28。positions 0..=26 は concrete な非 PCM filler entry、position 27 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 28 の singleton domain（len ≤ 27 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window proof の分担領域）",
    "prefix 長は 28 の singleton length で scan 高々 28 iteration。first-match position 27 と scan iteration 28 の frontier。長さ 29 以上と任意長 Vec/動的 Vec 表現は含まない。len 28 で first-match position 26 の入力は scan が position 26 で止まるため bounded-length-27 tail-window proof の len 27 witness と同じ出力を与える。unwind 31 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-28 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 28 × position 27 symbolic / 0..=26 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 27 と position 0..=26 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window proof との union は固定 28 entry 配列の任意 prefix（長さ 0..=28）の全振る舞いを覆う",
    [
      "長さ 29 以降の sample description scan（bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 29..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len29": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 29 entry の sound entry 配列の prefix 長 29。positions 0..=27 は concrete な非 PCM filler entry、position 28 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 29 の singleton domain（len ≤ 28 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window proof の分担領域）",
    "prefix 長は 29 の singleton length で scan 高々 29 iteration。first-match position 28 と scan iteration 29 の frontier。長さ 30 以上と任意長 Vec/動的 Vec 表現は含まない。len 29 で first-match position 27 の入力は scan が position 27 で止まるため bounded-length-28 tail-window proof の len 28 witness と同じ出力を与える。unwind 32 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-29 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 29 × position 28 symbolic / 0..=27 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 28 と position 0..=27 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window proof との union は固定 29 entry 配列の任意 prefix（長さ 0..=29）の全振る舞いを覆う",
    [
      "長さ 30 以降の sample description scan（bounded-length-30 / bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 30..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len30": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 30 entry の sound entry 配列の prefix 長 30。positions 0..=28 は concrete な非 PCM filler entry、position 29 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 30 の singleton domain（len ≤ 29 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window proof の分担領域）",
    "prefix 長は 30 の singleton length で scan 高々 30 iteration。first-match position 29 と scan iteration 30 の frontier。長さ 31 以上と任意長 Vec/動的 Vec 表現は含まない。len 30 で first-match position 28 の入力は scan が position 28 で止まるため bounded-length-29 tail-window proof の len 29 witness と同じ出力を与える。unwind 33 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-30 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 30 × position 29 symbolic / 0..=28 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 29 と position 0..=28 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window proof との union は固定 30 entry 配列の任意 prefix（長さ 0..=30）の全振る舞いを覆う",
    [
      "長さ 31 以降の sample description scan（bounded-length-31 / bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 31..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len31": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 31 entry の sound entry 配列の prefix 長 31。positions 0..=29 は concrete な非 PCM filler entry、position 30 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 31 の singleton domain（len ≤ 30 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window proof の分担領域）",
    "prefix 長は 31 の singleton length で scan 高々 31 iteration。first-match position 30 と scan iteration 31 の frontier。長さ 32 以上と任意長 Vec/動的 Vec 表現は含まない。len 31 で first-match position 29 の入力は scan が position 29 で止まるため bounded-length-30 tail-window proof の len 30 witness と同じ出力を与える。unwind 34 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-31 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 31 × position 30 symbolic / 0..=29 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 30 と position 0..=29 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window proof との union は固定 31 entry 配列の任意 prefix（長さ 0..=31）の全振る舞いを覆う",
    [
      "長さ 32 以降の sample description scan（bounded-length-32 / bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 32..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len32": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 32 entry の sound entry 配列の prefix 長 32。positions 0..=30 は concrete な非 PCM filler entry、position 31 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 32 の singleton domain（len ≤ 31 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window proof の分担領域）",
    "prefix 長は 32 の singleton length で scan 高々 32 iteration。first-match position 31 と scan iteration 32 の frontier。長さ 33 以上と任意長 Vec/動的 Vec 表現は含まない。len 32 で first-match position 30 の入力は scan が position 30 で止まるため bounded-length-31 tail-window proof の len 31 witness と同じ出力を与える。unwind 35 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-32 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 32 × position 31 symbolic / 0..=30 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 31 と position 0..=30 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window proof との union は固定 32 entry 配列の任意 prefix（長さ 0..=32）の全振る舞いを覆う",
    [
      "長さ 33 以降の sample description scan（bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 33..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len32/",
    "first PCM scan を先頭 24 entryへ制限する production mutation を bounded-length-25 / bounded-length-26 / bounded-length-27 / bounded-length-28 / bounded-length-29 / bounded-length-30 / bounded-length-31 / bounded-length-32 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len24-tail proof では検出不能な len 25..=32 × positions 24..=31 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len33": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 33 entry の sound entry 配列の prefix 長 33。positions 0..=31 は concrete な非 PCM filler entry、position 32 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 33 の singleton domain（len ≤ 32 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window proof の分担領域）",
    "prefix 長は 33 の singleton length で scan 高々 33 iteration。first-match position 32 と scan iteration 33 の frontier。長さ 34 以上と任意長 Vec/動的 Vec 表現は含まない。len 33 で first-match position 31 の入力は scan が position 31 で止まるため bounded-length-32 tail-window proof の len 32 witness と同じ出力を与える。unwind 36 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-33 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 33 × position 32 symbolic / 0..=31 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 32 と position 0..=31 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window proof との union は固定 33 entry 配列の任意 prefix（長さ 0..=33）の全振る舞いを覆う",
    [
      "長さ 34 以降の sample description scan（bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 34..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len34": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 34 entry の sound entry 配列の prefix 長 34。positions 0..=32 は concrete な非 PCM filler entry、position 33 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 34 の singleton domain（len ≤ 33 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window proof の分担領域）",
    "prefix 長は 34 の singleton length で scan 高々 34 iteration。first-match position 33 と scan iteration 34 の frontier。長さ 35 以上と任意長 Vec/動的 Vec 表現は含まない。len 34 で first-match position 32 の入力は scan が position 32 で止まるため bounded-length-33 tail-window proof の len 33 witness と同じ出力を与える。unwind 37 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-34 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 34 × position 33 symbolic / 0..=32 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 33 と position 0..=32 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window proof との union は固定 34 entry 配列の任意 prefix（長さ 0..=34）の全振る舞いを覆う",
    [
      "長さ 35 以降の sample description scan（bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 35..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len35": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 35 entry の sound entry 配列の prefix 長 35。positions 0..=33 は concrete な非 PCM filler entry、position 34 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 35 の singleton domain（len ≤ 34 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window proof の分担領域）",
    "prefix 長は 35 の singleton length で scan 高々 35 iteration。first-match position 34 と scan iteration 35 の frontier。長さ 36 以上と任意長 Vec/動的 Vec 表現は含まない。len 35 で first-match position 33 の入力は scan が position 33 で止まるため bounded-length-34 tail-window proof の len 34 witness と同じ出力を与える。unwind 38 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-35 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 35 × position 34 symbolic / 0..=33 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 34 と position 0..=33 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window proof との union は固定 35 entry 配列の任意 prefix（長さ 0..=35）の全振る舞いを覆う",
    [
      "長さ 36 以降の sample description scan（bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 36..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len36": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 36 entry の sound entry 配列の prefix 長 36。positions 0..=34 は concrete な非 PCM filler entry、position 35 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 36 の singleton domain（len ≤ 35 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window proof の分担領域）",
    "prefix 長は 36 の singleton length で scan 高々 36 iteration。first-match position 35 と scan iteration 36 の frontier。長さ 37 以上と任意長 Vec/動的 Vec 表現は含まない。len 36 で first-match position 34 の入力は scan が position 34 で止まるため bounded-length-35 tail-window proof の len 35 witness と同じ出力を与える。unwind 39 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-36 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 36 × position 35 symbolic / 0..=34 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 35 と position 0..=34 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window proof との union は固定 36 entry 配列の任意 prefix（長さ 0..=36）の全振る舞いを覆う",
    [
      "長さ 37 以降の sample description scan（bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 37..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len37": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 37 entry の sound entry 配列の prefix 長 37。positions 0..=35 は concrete な非 PCM filler entry、position 36 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 37 の singleton domain（len ≤ 36 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window proof の分担領域）",
    "prefix 長は 37 の singleton length で scan 高々 37 iteration。first-match position 36 と scan iteration 37 の frontier。長さ 38 以上と任意長 Vec/動的 Vec 表現は含まない。len 37 で first-match position 35 の入力は scan が position 35 で止まるため bounded-length-36 tail-window proof の len 36 witness と同じ出力を与える。unwind 40 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-37 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 37 × position 36 symbolic / 0..=35 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 36 と position 0..=35 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window proof との union は固定 37 entry 配列の任意 prefix（長さ 0..=37）の全振る舞いを覆う",
    [
      "長さ 38 以降の sample description scan（bounded-length-38 / bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 38..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len38": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 38 entry の sound entry 配列の prefix 長 38。positions 0..=36 は concrete な非 PCM filler entry、position 37 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 38 の singleton domain（len ≤ 37 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window proof の分担領域）",
    "prefix 長は 38 の singleton length で scan 高々 38 iteration。first-match position 37 と scan iteration 38 の frontier。長さ 39 以上と任意長 Vec/動的 Vec 表現は含まない。len 38 で first-match position 36 の入力は scan が position 36 で止まるため bounded-length-37 tail-window proof の len 37 witness と同じ出力を与える。unwind 41 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-38 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 38 × position 37 symbolic / 0..=36 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 37 と position 0..=36 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window proof との union は固定 38 entry 配列の任意 prefix（長さ 0..=38）の全振る舞いを覆う",
    [
      "長さ 39 以降の sample description scan（bounded-length-39 / bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 39..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len39": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 39 entry の sound entry 配列の prefix 長 39。positions 0..=37 は concrete な非 PCM filler entry、position 38 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 39 の singleton domain（len ≤ 38 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window proof の分担領域）",
    "prefix 長は 39 の singleton length で scan 高々 39 iteration。first-match position 38 と scan iteration 39 の frontier。長さ 40 以上と任意長 Vec/動的 Vec 表現は含まない。len 39 で first-match position 37 の入力は scan が position 37 で止まるため bounded-length-38 tail-window proof の len 38 witness と同じ出力を与える。unwind 42 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-39 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 39 × position 38 symbolic / 0..=37 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 38 と position 0..=37 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window proof との union は固定 39 entry 配列の任意 prefix（長さ 0..=39）の全振る舞いを覆う",
    [
      "長さ 40 以降の sample description scan（bounded-length-40 / bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 40..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len40": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 40 entry の sound entry 配列の prefix 長 40。positions 0..=38 は concrete な非 PCM filler entry、position 39 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 40 の singleton domain（len ≤ 39 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window proof の分担領域）",
    "prefix 長は 40 の singleton length で scan 高々 40 iteration。first-match position 39 と scan iteration 40 の frontier。長さ 41 以上と任意長 Vec/動的 Vec 表現は含まない。len 40 で first-match position 38 の入力は scan が position 38 で止まるため bounded-length-39 tail-window proof の len 39 witness と同じ出力を与える。unwind 43 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-40 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 40 × position 39 symbolic / 0..=38 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 39 と position 0..=38 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window proof との union は固定 40 entry 配列の任意 prefix（長さ 0..=40）の全振る舞いを覆う",
    [
      "長さ 41 以降の sample description scan（bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 41..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len40/",
    "first PCM scan を先頭 32 entryへ制限する production mutation を bounded-length-33 / bounded-length-34 / bounded-length-35 / bounded-length-36 / bounded-length-37 / bounded-length-38 / bounded-length-39 / bounded-length-40 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len32-tail proof では検出不能な len 33..=40 × positions 32..=39 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len41": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 41 entry の sound entry 配列の prefix 長 41。positions 0..=39 は concrete な非 PCM filler entry、position 40 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 41 の singleton domain（len ≤ 40 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window proof の分担領域）",
    "prefix 長は 41 の singleton length で scan 高々 41 iteration。first-match position 40 と scan iteration 41 の frontier。長さ 42 以上と任意長 Vec/動的 Vec 表現は含まない。len 41 で first-match position 39 の入力は scan が position 39 で止まるため bounded-length-40 tail-window proof の len 40 witness と同じ出力を与える。unwind 44 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-41 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 41 × position 40 symbolic / 0..=39 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 40 と position 0..=39 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window proof との union は固定 41 entry 配列の任意 prefix（長さ 0..=41）の全振る舞いを覆う",
    [
      "長さ 42 以降の sample description scan（bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 42..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len42": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 42 entry の sound entry 配列の prefix 長 42。positions 0..=40 は concrete な非 PCM filler entry、position 41 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 42 の singleton domain（len ≤ 41 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window proof の分担領域）",
    "prefix 長は 42 の singleton length で scan 高々 42 iteration。first-match position 41 と scan iteration 42 の frontier。長さ 43 以上と任意長 Vec/動的 Vec 表現は含まない。len 42 で first-match position 40 の入力は scan が position 40 で止まるため bounded-length-41 tail-window proof の len 41 witness と同じ出力を与える。unwind 45 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-42 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 42 × position 41 symbolic / 0..=40 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 41 と position 0..=40 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window proof との union は固定 42 entry 配列の任意 prefix（長さ 0..=42）の全振る舞いを覆う",
    [
      "長さ 43 以降の sample description scan（bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 43..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len43": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 43 entry の sound entry 配列の prefix 長 43。positions 0..=41 は concrete な非 PCM filler entry、position 42 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 43 の singleton domain（len ≤ 42 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window proof の分担領域）",
    "prefix 長は 43 の singleton length で scan 高々 43 iteration。first-match position 42 と scan iteration 43 の frontier。長さ 44 以上と任意長 Vec/動的 Vec 表現は含まない。len 43 で first-match position 41 の入力は scan が position 41 で止まるため bounded-length-42 tail-window proof の len 42 witness と同じ出力を与える。unwind 46 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-43 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 43 × position 42 symbolic / 0..=41 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 42 と position 0..=41 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window proof との union は固定 43 entry 配列の任意 prefix（長さ 0..=43）の全振る舞いを覆う",
    [
      "長さ 44 以降の sample description scan（bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 44..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len44": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 44 entry の sound entry 配列の prefix 長 44。positions 0..=42 は concrete な非 PCM filler entry、position 43 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 44 の singleton domain（len ≤ 43 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window proof の分担領域）",
    "prefix 長は 44 の singleton length で scan 高々 44 iteration。first-match position 43 と scan iteration 44 の frontier。長さ 45 以上と任意長 Vec/動的 Vec 表現は含まない。len 44 で first-match position 42 の入力は scan が position 42 で止まるため bounded-length-43 tail-window proof の len 43 witness と同じ出力を与える。unwind 47 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-44 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 44 × position 43 symbolic / 0..=42 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 43 と position 0..=42 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window proof との union は固定 44 entry 配列の任意 prefix（長さ 0..=44）の全振る舞いを覆う",
    [
      "長さ 45 以降の sample description scan（bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 45..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len45": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 45 entry の sound entry 配列の prefix 長 45。positions 0..=43 は concrete な非 PCM filler entry、position 44 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 45 の singleton domain（len ≤ 44 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window proof の分担領域）",
    "prefix 長は 45 の singleton length で scan 高々 45 iteration。first-match position 44 と scan iteration 45 の frontier。長さ 46 以上と任意長 Vec/動的 Vec 表現は含まない。len 45 で first-match position 43 の入力は scan が position 43 で止まるため bounded-length-44 tail-window proof の len 44 witness と同じ出力を与える。unwind 48 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-45 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 45 × position 44 symbolic / 0..=43 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 44 と position 0..=43 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window proof との union は固定 45 entry 配列の任意 prefix（長さ 0..=45）の全振る舞いを覆う",
    [
      "長さ 46 以降の sample description scan（bounded-length-46 / bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 46..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len46": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 46 entry の sound entry 配列の prefix 長 46。positions 0..=44 は concrete な非 PCM filler entry、position 45 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 46 の singleton domain（len ≤ 45 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window proof の分担領域）",
    "prefix 長は 46 の singleton length で scan 高々 46 iteration。first-match position 45 と scan iteration 46 の frontier。長さ 47 以上と任意長 Vec/動的 Vec 表現は含まない。len 46 で first-match position 44 の入力は scan が position 44 で止まるため bounded-length-45 tail-window proof の len 45 witness と同じ出力を与える。unwind 49 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-46 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 46 × position 45 symbolic / 0..=44 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 45 と position 0..=44 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window proof との union は固定 46 entry 配列の任意 prefix（長さ 0..=46）の全振る舞いを覆う",
    [
      "長さ 47 以降の sample description scan（bounded-length-47 / bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 47..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len47": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 47 entry の sound entry 配列の prefix 長 47。positions 0..=45 は concrete な非 PCM filler entry、position 46 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 47 の singleton domain（len ≤ 46 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window proof の分担領域）",
    "prefix 長は 47 の singleton length で scan 高々 47 iteration。first-match position 46 と scan iteration 47 の frontier。長さ 48 以上と任意長 Vec/動的 Vec 表現は含まない。len 47 で first-match position 45 の入力は scan が position 45 で止まるため bounded-length-46 tail-window proof の len 46 witness と同じ出力を与える。unwind 50 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-47 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 47 × position 46 symbolic / 0..=45 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 46 と position 0..=45 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window proof との union は固定 47 entry 配列の任意 prefix（長さ 0..=47）の全振る舞いを覆う",
    [
      "長さ 48 以降の sample description scan（bounded-length-48 / bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 48..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len48": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 48 entry の sound entry 配列の prefix 長 48。positions 0..=46 は concrete な非 PCM filler entry、position 47 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 48 の singleton domain（len ≤ 47 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window proof の分担領域）",
    "prefix 長は 48 の singleton length で scan 高々 48 iteration。first-match position 47 と scan iteration 48 の frontier。長さ 49 以上と任意長 Vec/動的 Vec 表現は含まない。len 48 で first-match position 46 の入力は scan が position 46 で止まるため bounded-length-47 tail-window proof の len 47 witness と同じ出力を与える。unwind 51 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-48 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 48 × position 47 symbolic / 0..=46 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 47 と position 0..=46 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window proof との union は固定 48 entry 配列の任意 prefix（長さ 0..=48）の全振る舞いを覆う",
    [
      "長さ 49 以降の sample description scan（bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 49..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len48/",
    "first PCM scan を先頭 40 entryへ制限する production mutation を bounded-length-41 / bounded-length-42 / bounded-length-43 / bounded-length-44 / bounded-length-45 / bounded-length-46 / bounded-length-47 / bounded-length-48 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len40-tail proof では検出不能な len 41..=48 × positions 40..=47 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len49": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 49 entry の sound entry 配列の prefix 長 49。positions 0..=47 は concrete な非 PCM filler entry、position 48 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 49 の singleton domain（len ≤ 48 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window proof の分担領域）",
    "prefix 長は 49 の singleton length で scan 高々 49 iteration。first-match position 48 と scan iteration 49 の frontier。長さ 50 以上と任意長 Vec/動的 Vec 表現は含まない。len 49 で first-match position 47 の入力は scan が position 47 で止まるため bounded-length-48 tail-window proof の len 48 witness と同じ出力を与える。unwind 52 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-49 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 49 × position 48 symbolic / 0..=47 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 48 と position 0..=47 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window proof との union は固定 49 entry 配列の任意 prefix（長さ 0..=49）の全振る舞いを覆う",
    [
      "長さ 50 以降の sample description scan（bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 50..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len50": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 50 entry の sound entry 配列の prefix 長 50。positions 0..=48 は concrete な非 PCM filler entry、position 49 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 50 の singleton domain（len ≤ 49 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window proof の分担領域）",
    "prefix 長は 50 の singleton length で scan 高々 50 iteration。first-match position 49 と scan iteration 50 の frontier。長さ 51 以上と任意長 Vec/動的 Vec 表現は含まない。len 50 で first-match position 48 の入力は scan が position 48 で止まるため bounded-length-49 tail-window proof の len 49 witness と同じ出力を与える。unwind 53 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-50 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 50 × position 49 symbolic / 0..=48 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 49 と position 0..=48 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window proof との union は固定 50 entry 配列の任意 prefix（長さ 0..=50）の全振る舞いを覆う",
    [
      "長さ 51 以降の sample description scan（bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 51..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len51": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 51 entry の sound entry 配列の prefix 長 51。positions 0..=49 は concrete な非 PCM filler entry、position 50 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 51 の singleton domain（len ≤ 50 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window proof の分担領域）",
    "prefix 長は 51 の singleton length で scan 高々 51 iteration。first-match position 50 と scan iteration 51 の frontier。長さ 52 以上と任意長 Vec/動的 Vec 表現は含まない。len 51 で first-match position 49 の入力は scan が position 49 で止まるため bounded-length-50 tail-window proof の len 50 witness と同じ出力を与える。unwind 54 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-51 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 51 × position 50 symbolic / 0..=49 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 50 と position 0..=49 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window proof との union は固定 51 entry 配列の任意 prefix（長さ 0..=51）の全振る舞いを覆う",
    [
      "長さ 52 以降の sample description scan（bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 52..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len52": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 52 entry の sound entry 配列の prefix 長 52。positions 0..=50 は concrete な非 PCM filler entry、position 51 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 52 の singleton domain（len ≤ 51 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window proof の分担領域）",
    "prefix 長は 52 の singleton length で scan 高々 52 iteration。first-match position 51 と scan iteration 52 の frontier。長さ 53 以上と任意長 Vec/動的 Vec 表現は含まない。len 52 で first-match position 50 の入力は scan が position 50 で止まるため bounded-length-51 tail-window proof の len 51 witness と同じ出力を与える。unwind 55 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-52 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 52 × position 51 symbolic / 0..=50 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 51 と position 0..=50 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window proof との union は固定 52 entry 配列の任意 prefix（長さ 0..=52）の全振る舞いを覆う",
    [
      "長さ 53 以降の sample description scan（bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 53..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len53": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 53 entry の sound entry 配列の prefix 長 53。positions 0..=51 は concrete な非 PCM filler entry、position 52 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 53 の singleton domain（len ≤ 52 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window proof の分担領域）",
    "prefix 長は 53 の singleton length で scan 高々 53 iteration。first-match position 52 と scan iteration 53 の frontier。長さ 54 以上と任意長 Vec/動的 Vec 表現は含まない。len 53 で first-match position 51 の入力は scan が position 51 で止まるため bounded-length-52 tail-window proof の len 52 witness と同じ出力を与える。unwind 56 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-53 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 53 × position 52 symbolic / 0..=51 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 52 と position 0..=51 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window proof との union は固定 53 entry 配列の任意 prefix（長さ 0..=53）の全振る舞いを覆う",
    [
      "長さ 54 以降の sample description scan（bounded-length-54 / bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 54..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len54": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 54 entry の sound entry 配列の prefix 長 54。positions 0..=52 は concrete な非 PCM filler entry、position 53 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 54 の singleton domain（len ≤ 53 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window proof の分担領域）",
    "prefix 長は 54 の singleton length で scan 高々 54 iteration。first-match position 53 と scan iteration 54 の frontier。長さ 55 以上と任意長 Vec/動的 Vec 表現は含まない。len 54 で first-match position 52 の入力は scan が position 52 で止まるため bounded-length-53 tail-window proof の len 53 witness と同じ出力を与える。unwind 57 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-54 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 54 × position 53 symbolic / 0..=52 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 53 と position 0..=52 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window proof との union は固定 54 entry 配列の任意 prefix（長さ 0..=54）の全振る舞いを覆う",
    [
      "長さ 55 以降の sample description scan（bounded-length-55 / bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 55..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len55": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 55 entry の sound entry 配列の prefix 長 55。positions 0..=53 は concrete な非 PCM filler entry、position 54 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 55 の singleton domain（len ≤ 54 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window proof の分担領域）",
    "prefix 長は 55 の singleton length で scan 高々 55 iteration。first-match position 54 と scan iteration 55 の frontier。長さ 56 以上と任意長 Vec/動的 Vec 表現は含まない。len 55 で first-match position 53 の入力は scan が position 53 で止まるため bounded-length-54 tail-window proof の len 54 witness と同じ出力を与える。unwind 58 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-55 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 55 × position 54 symbolic / 0..=53 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 54 と position 0..=53 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window proof との union は固定 55 entry 配列の任意 prefix（長さ 0..=55）の全振る舞いを覆う",
    [
      "長さ 56 以降の sample description scan（bounded-length-56 / bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 56..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len56": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 56 entry の sound entry 配列の prefix 長 56。positions 0..=54 は concrete な非 PCM filler entry、position 55 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 56 の singleton domain（len ≤ 55 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window proof の分担領域）",
    "prefix 長は 56 の singleton length で scan 高々 56 iteration。first-match position 55 と scan iteration 56 の frontier。長さ 57 以上と任意長 Vec/動的 Vec 表現は含まない。len 56 で first-match position 54 の入力は scan が position 54 で止まるため bounded-length-55 tail-window proof の len 55 witness と同じ出力を与える。unwind 59 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-56 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 56 × position 55 symbolic / 0..=54 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 55 と position 0..=54 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window proof との union は固定 56 entry 配列の任意 prefix（長さ 0..=56）の全振る舞いを覆う",
    [
      "長さ 57 以降の sample description scan（bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail-window proof が len 57..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len56/",
    "first PCM scan を先頭 48 entryへ制限する production mutation を bounded-length-49 / bounded-length-50 / bounded-length-51 / bounded-length-52 / bounded-length-53 / bounded-length-54 / bounded-length-55 / bounded-length-56 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len48-tail proof では検出不能な len 49..=56 × positions 48..=55 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len57": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 57 entry の sound entry 配列の prefix 長 57。positions 0..=55 は concrete な非 PCM filler entry、position 56 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 57 の singleton domain（len ≤ 56 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window proof の分担領域）",
    "prefix 長は 57 の singleton length で scan 高々 57 iteration。first-match position 56 と scan iteration 57 の frontier。長さ 58 以上と任意長 Vec/動的 Vec 表現は含まない。len 57 で first-match position 55 の入力は scan が position 55 で止まるため bounded-length-56 tail-window proof の len 56 witness と同じ出力を与える。unwind 60 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-57 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 57 × position 56 symbolic / 0..=55 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 56 と position 0..=55 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window proof との union は固定 57 entry 配列の任意 prefix（長さ 0..=57）の全振る舞いを覆う",
    [
      "長さ 58 以降の sample description scan（bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window / bounded-length-63 tail-window / bounded-length-64 tail-window proof が len 58..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len58": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 58 entry の sound entry 配列の prefix 長 58。positions 0..=56 は concrete な非 PCM filler entry、position 57 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 58 の singleton domain（len ≤ 57 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window proof の分担領域）",
    "prefix 長は 58 の singleton length で scan 高々 58 iteration。first-match position 57 と scan iteration 58 の frontier。長さ 59 以上と任意長 Vec/動的 Vec 表現は含まない。len 58 で first-match position 56 の入力は scan が position 56 で止まるため bounded-length-57 tail-window proof の len 57 witness と同じ出力を与える。unwind 61 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-58 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 58 × position 57 symbolic / 0..=56 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 57 と position 0..=56 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window proof との union は固定 58 entry 配列の任意 prefix（長さ 0..=58）の全振る舞いを覆う",
    [
      "長さ 59 以降の sample description scan（bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window / bounded-length-63 tail-window / bounded-length-64 tail-window proof が len 59..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len59": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 59 entry の sound entry 配列の prefix 長 59。positions 0..=57 は concrete な非 PCM filler entry、position 58 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 59 の singleton domain（len ≤ 58 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window proof の分担領域）",
    "prefix 長は 59 の singleton length で scan 高々 59 iteration。first-match position 58 と scan iteration 59 の frontier。長さ 60 以上と任意長 Vec/動的 Vec 表現は含まない。len 59 で first-match position 57 の入力は scan が position 57 で止まるため bounded-length-58 tail-window proof の len 58 witness と同じ出力を与える。unwind 62 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-59 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 59 × position 58 symbolic / 0..=57 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 58 と position 0..=57 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window proof との union は固定 59 entry 配列の任意 prefix（長さ 0..=59）の全振る舞いを覆う",
    [
      "長さ 60 以降の sample description scan（bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window / bounded-length-63 tail-window / bounded-length-64 tail-window proof が len 60..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len60": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 60 entry の sound entry 配列の prefix 長 60。positions 0..=58 は concrete な非 PCM filler entry、position 59 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 60 の singleton domain（len ≤ 59 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window proof の分担領域）",
    "prefix 長は 60 の singleton length で scan 高々 60 iteration。first-match position 59 と scan iteration 60 の frontier。長さ 61 以上と任意長 Vec/動的 Vec 表現は含まない。len 60 で first-match position 58 の入力は scan が position 58 で止まるため bounded-length-59 tail-window proof の len 59 witness と同じ出力を与える。unwind 63 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-60 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 60 × position 59 symbolic / 0..=58 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 59 と position 0..=58 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window proof との union は固定 60 entry 配列の任意 prefix（長さ 0..=60）の全振る舞いを覆う",
    [
      "長さ 61 以降の sample description scan（bounded-length-61 tail-window / bounded-length-62 tail-window / bounded-length-63 tail-window / bounded-length-64 tail-window proof が len 61..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len61": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 61 entry の sound entry 配列の prefix 長 61。positions 0..=59 は concrete な非 PCM filler entry、position 60 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 61 の singleton domain（len ≤ 60 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window proof の分担領域）",
    "prefix 長は 61 の singleton length で scan 高々 61 iteration。first-match position 60 と scan iteration 61 の frontier。長さ 62 以上と任意長 Vec/動的 Vec 表現は含まない。len 61 で first-match position 59 の入力は scan が position 59 で止まるため bounded-length-60 tail-window proof の len 60 witness と同じ出力を与える。unwind 64 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-61 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 61 × position 60 symbolic / 0..=59 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 60 と position 0..=59 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window proof との union は固定 61 entry 配列の任意 prefix（長さ 0..=61）の全振る舞いを覆う",
    [
      "長さ 62 以降の sample description scan（bounded-length-62 tail-window / bounded-length-63 tail-window / bounded-length-64 tail-window proof が len 62..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len62": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 62 entry の sound entry 配列の prefix 長 62。positions 0..=60 は concrete な非 PCM filler entry、position 61 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 62 の singleton domain（len ≤ 61 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window proof の分担領域）",
    "prefix 長は 62 の singleton length で scan 高々 62 iteration。first-match position 61 と scan iteration 62 の frontier。長さ 63 以上と任意長 Vec/動的 Vec 表現は含まない。len 62 で first-match position 60 の入力は scan が position 60 で止まるため bounded-length-61 tail-window proof の len 61 witness と同じ出力を与える。unwind 65 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-62 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 62 × position 61 symbolic / 0..=60 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 61 と position 0..=60 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window proof との union は固定 62 entry 配列の任意 prefix（長さ 0..=62）の全振る舞いを覆う",
    [
      "長さ 63 以降の sample description scan（bounded-length-63 tail-window / bounded-length-64 tail-window proof が len 63..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len63": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 63 entry の sound entry 配列の prefix 長 63。positions 0..=61 は concrete な非 PCM filler entry、position 62 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 63 の singleton domain（len ≤ 62 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window proof の分担領域）",
    "prefix 長は 63 の singleton length で scan 高々 63 iteration。first-match position 62 と scan iteration 63 の frontier。長さ 64 以上と任意長 Vec/動的 Vec 表現は含まない。len 63 で first-match position 61 の入力は scan が position 61 で止まるため bounded-length-62 tail-window proof の len 62 witness と同じ出力を与える。unwind 66 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-63 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 63 × position 62 symbolic / 0..=61 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 62 と position 0..=61 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window proof との union は固定 63 entry 配列の任意 prefix（長さ 0..=63）の全振る舞いを覆う",
    [
      "長さ 64 以降の sample description scan（bounded-length-64 tail-window proof が len 64..=64 を担当。長さ 65 以降は未証明）",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-first-selection-bounded-len64": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs first_pcm_declaration",
    "固定 64 entry の sound entry 配列の prefix 長 64。positions 0..=62 は concrete な非 PCM filler entry、position 63 は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain。prefix 長は 64 の singleton domain（len ≤ 63 は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window / bounded-length-63 tail-window proof の分担領域）",
    "prefix 長は 64 の singleton length で scan 高々 64 iteration。first-match position 63 と scan iteration 64 の frontier。長さ 65 以上と任意長 Vec/動的 Vec 表現は含まない。len 64 で first-match position 62 の入力は scan が position 62 で止まるため bounded-length-63 tail-window proof の len 63 witness と同じ出力を与える。unwind 67 は scan/oracle loop/fourcc 比較を覆う structural bound（dead unroll を抑えるため実 iteration 上限に近い bound）",
    "input narrowing assume・stub なし。長さは singleton exact domain。Option presence bit も exact reparameterization",
    [
      "bounded-length-64 tail-window first-match/stop-rule/no-match complement の 1 harness",
      "len 64 × position 63 symbolic / 0..=62 concrete 非 PCM filler の Input Domain 分割。scan 出力は first PCM position までの entry のみの関数であり、len ≤ 63 と position 0..=62 の witness は bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window / bounded-length-63 tail-window proof が所有する。first-match 条件は独立 oracle の位置照合で記述",
      "production first_pcm_declaration seam。sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks と最初の extraction selection が同じ production first_pcm_declaration を共有すること。既存 len2/len3/bounded-len parser oracle が実 decode_mp4 の固定長接続を所有し、本 proof はその接続条件を弱めない。bounded-length-8 / bounded-length-12 tail-window / bounded-length-16 tail-window / bounded-length-18 tail-window / bounded-length-19 tail-window / bounded-length-20 tail-window / bounded-length-21 tail-window / bounded-length-22 tail-window / bounded-length-23 tail-window / bounded-length-24 tail-window / bounded-length-25 tail-window / bounded-length-26 tail-window / bounded-length-27 tail-window / bounded-length-28 tail-window / bounded-length-29 tail-window / bounded-length-30 tail-window / bounded-length-31 tail-window / bounded-length-32 tail-window / bounded-length-33 tail-window / bounded-length-34 tail-window / bounded-length-35 tail-window / bounded-length-36 tail-window / bounded-length-37 tail-window / bounded-length-38 tail-window / bounded-length-39 tail-window / bounded-length-40 tail-window / bounded-length-41 tail-window / bounded-length-42 tail-window / bounded-length-43 tail-window / bounded-length-44 tail-window / bounded-length-45 tail-window / bounded-length-46 tail-window / bounded-length-47 tail-window / bounded-length-48 tail-window / bounded-length-49 tail-window / bounded-length-50 tail-window / bounded-length-51 tail-window / bounded-length-52 tail-window / bounded-length-53 tail-window / bounded-length-54 tail-window / bounded-length-55 tail-window / bounded-length-56 tail-window / bounded-length-57 tail-window / bounded-length-58 tail-window / bounded-length-59 tail-window / bounded-length-60 tail-window / bounded-length-61 tail-window / bounded-length-62 tail-window / bounded-length-63 tail-window proof との union は固定 64 entry 配列の任意 prefix（長さ 0..=64）の全振る舞いを覆う",
    [
      "長さ 65 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-first-selection-bounded-len64/",
    "first PCM scan を先頭 56 entryへ制限する production mutation を bounded-length-57 / bounded-length-58 / bounded-length-59 / bounded-length-60 / bounded-length-61 / bounded-length-62 / bounded-length-63 / bounded-length-64 tail selection proof が VERIFICATION:- FAILED で検出（bounded-len56-tail proof では検出不能な len 57..=64 × positions 56..=63 領域）。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-track-inclusion": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs pcm_tracks filter の per-track predicate（first_pcm_declaration + pcm_supported_width の is_some_and 合成）",
    "固定 4 entry の sound entry 配列の prefix 長 0..=4。各 entry は full [u8;4] codec、full u16 channels/bits、full u32 sample_rate、presence bit付き lpcm flags/pcmC の fixed scalar declaration domain",
    "prefix 長 0..=4 を 1 harness で網羅。scan 高々 4 iteration + oracle scan。長さ 5 以降の prefix と任意長 Vec は含まない。unwind 10 は scan/oracle loop/fourcc 比較を覆う structural bound",
    "input narrowing assume・stub なし。prefix 長は exact reparameterization。Option presence bit も exact reparameterization",
    [
      "track-inclusion predicate の 1 harness",
      "4 entry × prefix 長 0..=4 × fixed scalar declaration domain。first PCM declaration の有無とその capability supported の合成のみを検査",
      "production first_pcm_declaration / pcm_supported_width seam。track 列挙・sample table/payload extraction/parser byte walking を除外",
    ],
    "pcm_tracks filter が各 track の sound entry 列へ first_pcm_declaration と pcm_supported_width を is_some_and で合成すること。first-match と capability の個別 proof・parser oracle の track-level 接続は既存 group が所有し、本 proof はその接続条件を弱めない",
    [
      "track 列挙を越える per-track predicate 以外の filter 振る舞い",
      "prefix 長 5 以降の sample description scan",
      "任意長 Vec/dynamic entry count/動的 Vec<SoundEntry> 表現上の scan",
      "parser integration whole-call symbolic proof",
      "sample table/payload extraction/conversion",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-track-inclusion-proof/",
    "pcm_supported_width の zero-channel/zero-rate guard を `||` から `&&` へ弱める production mutation を track-inclusion proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に再 Pass。",
  ),
  "mp4-pcm-connection": meta(
    ["MP4-PCM-EXTRACT-007"],
    "append_chunk_samples / append_mp4_sample_bytes / append_decoded_pcm_sample",
    "C1 は既処理 2 sample prefix + spc=2/sizes.len=4 の 1 chunk step。append 側 offset/size/sd は full scalar。C2 は data 8 byte・prefix 0..2 byte・1 entry の range/filter/copy representative。C5 は integer 3ch×2frame(width16)と float 2ch×2frame(width32)の全座標、有限 byte alphabet、prefix length=sample index",
    "C1 は 1 chunk/2 sample transition、C2 は 1 entry/最大2 byte copy、C5 は 1 sample transition。任意長・4+ entries・大容量 stream の Kani bounded exhaustive proof ではない",
    "kani::assume・fmt/alloc/IO stub・proof-only production 置換なし。byte alphabet/position selector は exact finite reparameterization。unwinding assertions 有効",
    [
      "C1 prefix step 1 + C2 prefix/filter/error step 1 + C5 integer/float prefix step 2 の 4 harness",
      "prefix を抽象化して保持し、1 transition の事後条件を検査。任意長は documented induction と parser oracle に分離",
      "production seam。table parser whole-call、dynamic allocation、compressed codec、diagnostics を除外",
    ],
    "C1: build_chunk_map が同じ append transitionをidx=0から適用すること。C2: extract_sample_bytes が同じ entry transitionをdecode orderに適用し、range arithmeticは mp4_sample_byte_range_exact に接続すること。C5: decode_pcm_bytes が indexed seamをsample_index順に適用し、scalar conversionは width別 proof に接続すること。任意有限列への合成は boundary に記録した documented inductionであり、machine-checked arbitrary-length theoremではない",
    [
      "任意長 invariant の machine-checked theorem",
      "4+ entries/table entries の Kani bounded exhaustive proof",
      "任意 byte alphabet の stream/copy",
      "3+ frame/channel の全組合せ",
      "multi-chunk whole-table materialization",
      "parser integration whole-call symbolic proof",
      "len4+ sample-description scan",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-connection-proof/",
    "chunk cursor reset、sample-description filter inversion、wire window shift の 3 mutationが対象 proofで検出され、byte-for-byte revert後に再Pass。",
  ),
  "mp4-c1-production-seam": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs append_chunk_samples",
    "既処理 2 sample の full tuple prefix、spc=2、残り sizes len=2(exact)または1(missing)、full u64 chunk base、full u32 current size/sd。proof-local independent oracle は chunk base + consumed size sum の u128 wide arithmetic で sample offset/end を計算する",
    "1 chunk/2 sample の finite-prefix step。任意長、spc!=2、任意 prefix length、multi-chunk composition は含まない",
    "kani::assume・fmt/alloc/IO stub・proof-only production 置換なし。missing/exact は sizes.len の exact finite reparameterization。unwinding assertions 有効",
    [
      "finite-prefix exact refinement の 1 harness",
      "tuple prefix/current sizes/base/sd は full scalar。prefix length/spc/sizes shape だけ bounded",
      "production append_chunk_samples seam。build_chunk_map の chunk loop、table parser、dynamic allocation、diagnostics を除外",
    ],
    "build_chunk_map が各 chunk boundary で同じ append_chunk_samples を idx/prefix を保ったまま呼ぶこと。SMT 独立モデルとの語彙対応は evidence の coupling table で固定するが、SMT artifact 自体と Rust oracle の等価性は cross-language machine proof ではない",
    [
      "C1 arbitrary-length production connection",
      "spc!=2 / sizes len 3+ / 任意 prefix length",
      "chunk loop composition",
      "size exhaustion trailing mismatch",
      "capacity/usize overflow/allocation",
      "parser integration whole-call symbolic proof",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-production-seam/",
    "overflow checked-add 前に idx を進める mutation と chunk cursor を base へ戻す mutationを proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に post-revert canonical lane が再 Pass。",
  ),
  "mp4-c1-chunk-loop": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs append_chunk_samples の 2 chunk composition seam",
    "空の map/idx=0 から始まる exact sizes len=2、spc 1+1 の 2 chunk。full u32 size 2 件、full u64 chunk base 2 件、sd は data-flow だけの固定 distinct nonzero representative 1/2。proof-local independent oracle は各 chunk base と checked end を u128 wide arithmetic で計算する",
    "2 chunk × 各 1 sample の finite composition。sizes len=2 exact。missing/trailing size、nonempty prefix、spc 2+、任意長 chunk 列は含まない",
    "kani::assume・fmt/alloc/IO stub・proof-only production 置換なし。Vec は production build_chunk_map と同じ sizes.len capacity から開始する。unwinding assertions 有効",
    [
      "2 chunk append composition refinement の 1 harness",
      "size/base は full scalar。sd は control-flow に影響しない data payload の固定 representative。chunk 数/spc/sizes shape だけ bounded",
      "production append_chunk_samples を 2 回 `?` で合成する proof shell。chunk_samples expansion、build_chunk_map caller loop、table parser、diagnostics を除外",
    ],
    "build_chunk_map が同じ append transition を同じ chunk 順・同じ `?` first-error stop で呼び、per-chunk 列と chunk_offsets の対応を保つこと。proof shell はその 2 boundary 分だけを再現し、caller loop 全体の refinement ではない",
    [
      "C1 arbitrary-length production connection",
      "3+ chunk / spc!=1 / nonempty prefix / sizes len mismatch",
      "full symbolic sd domain",
      "size exhaustion trailing mismatch と first error の caller 全体への接続",
      "capacity/usize overflow/allocation",
      "parser integration whole-call symbolic proof",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-chunk-loop/",
    "overflow checked-add 前に idx を進める production mutation を proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に post-revert canonical lane が再 Pass。",
  ),
  "mp4-c1-size-exhaustion": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs append_chunk_samples の 2 chunk missing-size / first-error seam",
    "空の map/idx=0 から始まる exact sizes len=1、spc 1+1 の 2 chunk。full u32 size 1 件、full u64 chunk base 2 件、sd は data-flow だけの固定 distinct nonzero representative 1/2。proof-local oracle は最初の sample end を u128 wide arithmetic で判定し、overflow 時の caller stop と成功時の第2 chunk missing size を分ける",
    "2 chunk × 各 1 sample の finite composition。sizes len=1 exact。第1 chunk の missing size、trailing size exhaustion、nonempty prefix、spc 2+、任意長 chunk 列は含まない",
    "kani::assume・fmt/alloc/IO stub・proof-only production 置換なし。Vec は production build_chunk_map と同じ sizes.len capacity から開始する。unwinding assertions 有効",
    [
      "第2 chunk missing size と first-error stop refinement の 1 harness",
      "size/base は full scalar。sd は control-flow に影響しない data payload の固定 representative。chunk 数/spc/sizes shape だけ bounded",
      "production append_chunk_samples を 2 回 `?` で合成する proof shell。chunk_samples expansion、build_chunk_map caller loop、table parser、diagnostics を除外",
    ],
    "build_chunk_map が同じ append transition を同じ chunk 順・同じ `?` first-error stop で呼び、per-chunk 列と chunk_offsets の対応を保つこと。proof shell は size len=1 の 2 boundary 分だけを再現し、caller loop 全体や trailing exhaustion の refinement ではない",
    [
      "C1 arbitrary-length production connection",
      "第1 chunk での missing size、trailing size exhaustion",
      "3+ chunk / spc!=1 / nonempty prefix / sizes len 0 または 2+",
      "full symbolic sd domain",
      "capacity/usize overflow/allocation",
      "parser integration whole-call symbolic proof",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-size-exhaustion/",
    "missing size を zero-sized sample へ置き換える production mutation を proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に post-revert canonical lane が再 Pass。",
  ),
  "mp4-c1-caller-loop": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs build_chunk_map caller loop / trailing exhaustion check",
    "2 つの isolated finite witness。first-error 側は sizes len=1・spc 1+1・第1 chunk base u64::MAX・size 1..=256・第2 chunk base 0..=255。trailing 側は sizes len=2・spc 1・size/base とも u8 由来 0..=255。stsc は固定 valid shape、sd は固定 distinct nonzero representative",
    "first-error は 2 chunk × 各 1 sample の extremal overflow witness、trailing は 1 chunk × 1 sample の small-scalar witness。任意長 chunk 列、任意 spc、full scalar domain、nonempty prefix は含まない",
    "kani::assume・fmt/alloc/IO stub・proof-only production 置換なし。Vec/state は production build_chunk_map 内部のものを使う。unwinding assertions 有効",
    [
      "first-error stop と trailing overlong rejection の 2 harness",
      "制御フローを分離する小さい有限 witness。full-width/任意長 input ではない",
      "production build_chunk_map caller loop を直接呼ぶ。chunk_samples expansion は fixed valid shape、table parser/diagnostics は除外",
    ],
    "proof-local shell と同じ append transition が caller で同じ順に使われること、accepted finite shape の chunk_offsets index 対応、任意長合成、B2b/B2c、B3 arbitrary trailing、cross-language oracle equivalence は残る",
    [
      "C1 arbitrary-length production connection",
      "production caller loop 全体の refinement",
      "accepted ordered concatenation/index correspondence の独立 seam",
      "3+ chunk / spc!=1 / nonempty prefix / full u64/u32 scalar domain",
      "capacity/usize overflow/allocation",
      "parser integration whole-call symbolic proof",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-caller-loop/",
    "caller の first-error propagation と trailing exhaustion check を壊す production mutation を対象 proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に post-revert canonical lane が再 Pass。",
  ),
  "mp4-c1-caller-success": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs build_chunk_map caller success / ordered concatenation seam",
    "2 chunk/3 sample の accepted finite domain。sizes len=3 exact、各 size は u8 由来 0..=255、各 chunk base は u8 由来 0..=255、stsc は fixed valid [(1,2,1),(2,1,2)]、sd は固定 distinct nonzero representative。small scalar により offset end overflow は発生せず map は受理される",
    "2 chunk × 合計 3 sample、stsc 2 run、sizes len=3 exact、u8 scalar witness。任意長 chunk 列、任意 spc、full u64/u32 scalar domain、missing/trailing size、nonempty prefix は含まない",
    "kani::assume・fmt/alloc/IO stub・proof-only production 置換なし。spc/shape は fixed representative。unwinding assertions 有効",
    [
      "accepted ordered concatenation/index correspondence refinement の 1 harness",
      "fixed stsc expansion order、chunk_offsets[chunk_i] index 対応、chunk 内および cross-chunk tuple ordering、exact consumption を独立 finite oracle と照合。sd は control-flow に影響しない固定 representative",
      "production build_chunk_map caller loop を直接呼ぶ。table parser、dynamic arbitrary length、diagnostics、I/O を除外",
    ],
    "append_chunk_samples の 1 transition proof と caller success finite refinement を、任意長 chunk/stsc/sizes domain へ合成すること。proof-local shell の composition と同じ transition が production caller の chunk 順・index 対応で使われることの残りの任意長接続、cross-language oracle equivalence は残る",
    [
      "C1 arbitrary-length production connection",
      "production caller loop 全体の refinement",
      "3+ chunk / spc 3+ / nonempty prefix / full u64/u32 scalar domain",
      "missing/trailing size exhaustion の accepted path との任意順序合成",
      "capacity/usize overflow/allocation",
      "parser integration whole-call symbolic proof",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-caller-success/",
    "caller が常に chunk_offsets[0] を使う production mutation を proof が VERIFICATION:- FAILED で検出。byte-for-byte revert 後に post-revert canonical lane が再 Pass。",
  ),
  "mp4-c1-arbitrary-caller": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs append_chunk_samples arbitrary-prefix unit-step seam",
    "samples prefix は Kani allocation model 上の任意長・任意内容・spare capacity 1、idx は sizes.len 以下の全位置、sizes は任意長/任意 u32 内容、chunk_offset/sd は full scalar。len は object layout を表現できる 2^40 以下の proof boundary",
    "append 1 transition。spc=1 のみ。build_chunk_map/chunk_samples/table parser/複数 chunk caller loop 全体、allocation/reallocation 自体は含まない",
    "kani::assume は allocation model の object-layout bound と idx<=sizes.len の入力整形だけ。fmt/IO stub・proof-only production 置換なし。unwinding assertions 有効。Vec content は Kani の uninitialized-allocation validity hook で任意化する",
    [
      "arbitrary-prefix unit append transition refinement の 1 harness",
      "missing/exact size、overflow partial push、idx 非対称、tuple 値、prefix 保持を full scalar/任意位置 witness で照合",
      "production append_chunk_samples を直接呼ぶ。caller loop 全体、stsc expansion、table parser、diagnostics を除外",
    ],
    "cvc5 の unit-chunk caller induction artifact が任意有限 list の ordered concatenation/exact consumption/index correspondenceを Pass。Kani artifact はその singleton transition shape が production append_chunk_samples の spc=1 transition と一致することを任意 prefix 上で示す。spc!=1、stsc expansion、caller loop 全体、cross-language oracle equivalence は残る",
    [
      "spc!=1 / stsc expansion / build_chunk_map caller loop 全体の任意長 refinement",
      "allocation/reallocation 自体と usize object-limit 2^40 超",
      "missing/trailing size exhaustion の任意順序合成",
      "parser integration whole-call symbolic proof",
      "cross-language oracle equivalence",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-arbitrary-caller/",
    "append tuple の offset を 1 ずらす production mutation を proof が VERIFICATION:- FAILED で検出し、byte-for-byte revert 後に canonical lane が再 Pass。",
  ),
  "mp4-c1-caller-adapter": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs append_chunk_map_entry / finish_chunk_map production caller seam",
    "step proof は samples prefix が Kani allocation model 上の任意長・任意内容・spare capacity 1、idx が sizes.len 以下、sizes が任意長/任意 u32、chunk_offset/sd が full scalar。terminal proof は overflow partial append/accepted/trailing/empty、長4 expanded input の非零代表 index 2、長1..=4 finite expanded inputの symbolic index quantification に対する production outer-loop seam witness",
    "adapter の 1 append transition、terminal contract、C1-PC-OL1a representative nonzero index production outer-loop seam、C1-PC-OL1b finite-shape symbolic index quantification。spc=1 のみ。stsc expansion、複数 chunk caller loop 全体、allocation/reallocation 自体、table parser は含まない",
    "kani::assume は allocation model の object-layout bound と idx<=sizes.len の入力整形だけ。fmt/IO stub・proof-only production 置換なし。unwinding assertions 有効。terminal proof の error message 照合に必要な固定 memcmp 展開だけ unwind を広げる",
    [
      "arbitrary-prefix adapter step と bounded terminal contract / OL1a representative witness / OL1b symbolic index witness の 2 harness",
      "step は missing/exact size、overflow、idx、tuple 値、prefix 保持を任意 prefix/full scalar で照合。terminal は production seam の index pairing、direct first-error Result、accepted exact finish、trailing rejection、empty successを代表 witnessで照合し、長1..=4 finite shapeの symbolic index pairing/exactly one appendを distinct scalarで照合",
      "production append_chunk_samples・build_chunk_map outer-loop body seam append_chunk_map_entry・finish_chunk_map を直接呼ぶ。build_chunk_map outer loop の任意長合成、chunk_samples expansion、table parser、diagnosticsを除外",
    ],
    "cvc5 caller-loop induction model の result-level exactnessと、production append arbitrary-prefix proofとの間で、production seam が mutable samples/idx state と direct Result を経て同じ unit transition と terminal error/success shapeへ写ることを固定する。任意長 outer-loop composition と cross-language memory-model equivalence は残る",
    [
      "production build_chunk_map outer loop 全体の arbitrary-length refinement",
      "spc!=1 / stsc expansion / missing と accepted の任意順序合成",
      "allocation/reallocation 自体と usize object-limit 2^40 超",
      "Vec frame/outer-loop invariant の direct Kani loop contract",
      "cross-language oracle/memory-model equivalence",
      "parser integration whole-call symbolic proof",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-symbolic-index/",
    "production seam が chunk_offsets[chunk_i] ではなく chunk_offsets[0] を使う index pairing mutation を terminal proof の symbolic index assertion が VERIFICATION:- FAILED で検出し、byte-for-byte revert 後に canonical lane を再実行。",
  ),
  "mp4-c1-spc2-outer-seam": meta(
    ["MP4-PCM-EXTRACT-007"],
    "crates/al-media/src/mp4.rs append_chunk_samples intra-chunk transition / append_chunk_map_entry outer-loop seam",
    "already-expanded per_chunk len 4 fixed、positions 0..3 exhaustive finite case split、target entry spc=2/full u32 sd/full u64 target base、decoy entries spc=1 distinct sd/offset、sizes len2 exact full u32。初期 state は empty samples/idx",
    "spc=2 intra-chunk transition composed with OL1b finite outer-loop index seam。constant position case splitのみ。stsc expansion、whole-loop composition、arbitrary prefix、Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、table parser は含まない",
    "kani::assume・fmt/IO stub・proof-only production 置換なし。unwinding assertions 有効。production append_chunk_map_entry/append_chunk_samples/finish_chunk_map を直接呼ぶ",
    [
      "position 0..3 の finite case split 4 harness",
      "same-index pairing、accepted 2 tuple ordered concatenation/cursor arithmetic/exact consumption、overflow accepted/rejected exact complement を full scalar size/base/sd で照合",
      "production outer-loop seam を 1 iterationだけ呼ぶ。複数 iteration/caller loop 全体、arbitrary prefix composition、stsc expansion、parser、diagnosticsを除外",
    ],
    "OL1b の finite outer-loop index seam に spc=2 intra-chunk cursor arithmeticを重ね、production seamが same-index pairingを保ったまま2 sample ordered concatenationを生成することを固定する。arbitrary prefix/whole-loop compositionと cross-language memory-model equivalence は残る",
    [
      "production build_chunk_map outer loop 全体の arbitrary-length refinement",
      "arbitrary prefix allocation との合成、複数 iteration、Vec frame/allocation",
      "arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、sentinel conversion",
      "cross-language oracle/memory-model equivalence",
      "parser integration whole-call symbolic proof",
      "diagnostics/I/O",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-c1-spc2-outer-seam/",
    "append_chunk_samples の intra-chunk cursor を chunk base へ戻す production mutation を 4 proof が VERIFICATION:- FAILED で検出し、byte-for-byte revert 後に canonical lane が再 Pass。",
  ),
  "mp4-pcm-extraction": meta(
    ["MP4-PCM-EXTRACT-007"],
    "mp4_sample_byte_range / decode_pcm_integer_sample",
    "byte range は full u64 offset・full u32 size・full usize data_len。integer conversion は 8/16/24/32 bit、LE/BE、signed/unsigned-offset の fixed symbolic wire bytes",
    "width+1 unwind。dynamic Vec/multi-sample ordering/copy は含まない",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし",
    [
      "byte range 1 + width別 conversion 4 の 5 harness",
      "full scalar width。wire byte storageだけ固定長",
      "production scalar extraction/conversion seam。stream copy/parser integration/float conversion を除外",
    ],
    "extract_sample_bytes が mp4_sample_byte_range を使い、decode_pcm_bytes integer loop が decode_pcm_integer_sample を使うこと",
    [
      "dynamic Vec concatenation",
      "複数 sample ordering/copy",
      "float conversion",
      "frame alignment/interleaving",
      "parser integration",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-extraction-proof/",
    "unsigned centering subtraction 除去を 4 件の integer conversion proof が検出し、range proof が無関係に Pass した ownership も記録済み。",
  ),
  "mp4-pcm-stream-copy": meta(
    ["MP4-PCM-EXTRACT-007"],
    "extract_sample_bytes",
    "3 entry、10 byte data、選択ごと最大 2 byte、合計最大 6 byte output の bounded representative stream。valid/copy-order と first-error precedence",
    "3 entry まで。4+ entries・任意長/大容量 stream は未証明",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwind 4、unwinding assertions 有効",
    [
      "copy-order/first-error の 2 harness",
      "entry数・data長・output長を小さい有限形状に固定し、byte値と範囲クラスは symbolic",
      "production stream-copy composition。table construction・parser integration・float/frame interleaving を除外",
    ],
    "production extract_sample_bytes が mp4_sample_byte_range を通して選択済み entry を decode-order で連結すること",
    [
      "4+ entries",
      "任意長/大容量 stream",
      "任意 byte alphabet",
      "multi-chunk materialization",
      "float conversion",
      "frame alignment/interleaving",
      "parser integration",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-stream-copy-proof/",
    "sample-description filter removal を両 proof が検出。",
  ),
  "mp4-pcm-decode": meta(
    ["MP4-PCM-EXTRACT-007"],
    "pcm_decode_validation / decode_pcm_bytes fixed small integer stream",
    "validation は full bool float・full u16 bits/channelsと width/channelsから構成する8 structural data length。stream ordering は 8/16/24/32-bit integer、2 channel/2 frame/4 sample、byte alphabet {00,01,7f,80,fe,ff,55,aa} の fixed small stream",
    "validation data lengthは8 representative shape。streamはwidth別に固定2 channel/2 frame。任意長 Vec、mono/other frame count、3+ channel/frameは未証明",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効。byte alphabetへの selector mappingは exact reparameterization",
    [
      "lane 全体は validation 1 + width 別 integer ordering 4 + width 別 float ordering 2。ここでは validation と integer ordering の 5 harness",
      "scalar axisは full symbolic、data length/stream shapeだけ structural representative",
      "production decode validation seam と production decode_pcm_bytes。parser integration・float conversion・dynamic lengthを除外",
    ],
    "pcm_decode_validation が production decode_pcm_bytes から呼ばれ、stream proof が同じ production decode_pcm_bytes を直接呼ぶこと。scalar conversion写像は既存 width別 proof と接続する",
    [
      "monoや3+ channel",
      "1 frameや3+ frame",
      "任意長/大容量 stream",
      "multi-chunk end-to-end materialization",
      "float32/float64 conversion",
      "parser integration",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-decode-proof/",
    "frame strideをwidthへ縮めるmutationを validation proof が検出。",
  ),
  "mp4-pcm-decode-shape-enum": meta(
    ["MP4-PCM-EXTRACT-007"],
    "pcm_decode_validation / decode_pcm_bytes / decode_pcm_sample_at / decode_pcm_integer_sample / decode_pcm_f32_sample / decode_pcm_f64_sample",
    "channels{1,2,3,4} × frames{1,2,3,4} の bounded shape grid を layout-major に 12 proof（integer width8/16/24/32 と float width32/64 の 6 width × shape 群 {le3: (1,1)(1,2)(2,1)(1,3)(3,1)・eq4: (1,4)(4,1)}、各々 concrete layout で decode。(2,2) は mp4-pcm-decode が所有）。data は 8 値 alphabet の symbolic byte 列で integer は 16 byte storage・float は WIDTH×4 byte storage、signed/big_endian は symbolic（float は signed=true 固定）",
    "decode_pcm_bytes の pcm_decode_validation→sample_count 確定→0..sample_count 順次 decode→SampleFormat 導出。shape proof は 1 proof あたり 1 width の concrete layout を shape ごとに直列に呼び、samples.len()=channels×frames・samples[frame×channels+channel] の per-sample bit・SampleFormat label（float は NaN 分類も）を独立 oracle と照合。unwind は proof ごとに 12。channels×frames>4 の shape・channels≥5・frames≥5・任意長 stream・symbolic layout field・全 byte domain・error 経路 reason text を含まない",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "decode_pcm_bytes shape enum の 12 harness",
      "shape proof は 6 width × 2 shape 群（le3: channels×frames≤3 の 5 shape、eq4: channels×frames=4 の (1,4)(4,1) 2 shape）の受理と per-position sample bit・SampleFormat label を照合。(2,2) は mp4-pcm-decode group が所有",
      "production decode_pcm_bytes 合成 seam。scalar per-sample 変換は mp4-pcm-extraction/mp4-pcm-float-conversion、stereo 2 frame の stream-order は mp4-pcm-decode、prefix step connection は mp4-pcm-connection が所有",
    ],
    "pcm_decode_validation が production decode_pcm_bytes から呼ばれ、shape proof が同じ production decode_pcm_bytes を直接呼ぶこと。sample_index=frame×channels+channel の index 対応は独立 C5 整数算術モデルと接続する",
    [
      "channels×frames>6 の shape・channels≥7・frames≥7 への一般化（product 5..=6 の bounded shape は mp4-pcm-decode-shape-enum-wide が所有。product>6 の内部形状 (2,4)(3,3)(4,2) 等は引き続き未証明）",
      "任意長/大容量 stream・multi-chunk end-to-end materialization",
      "data byte の全 256 値 domain（alphabet 8 値に限定）・symbolic layout field",
      "decode_pcm_bytes error 経路の UnsupportedWidth reason text 形式検証（format! 構築は solver budget リスクで未証明。MidSample/MidFrame static reason text・accept 境界・SampleFormat label は mp4-pcm-decode-error が所有、受理判定 classifier は mp4_decode_pcm_validation_bounded_exact が所有）",
      "C1/C2 任意長 production connection・parser integration whole-call",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-decode-shape-enum-proof/",
    "decode_pcm_integer_sample の endian dispatch を反転する production mutation を integer shape proof のうち width16/24/32 の 6 件（le3/eq4 各 3 width）が VERIFICATION:- FAILED で検出（big_endian symbolic のため wire byte 順が逆転）。width8 の 2 件は 1 byte sample で endian が値に影響しないため Pass、float proof 4 件は dispatch 外のため Pass のまま。byte-for-byte revert 後に 12/12 が再 Pass。",
  ),
  "mp4-pcm-decode-shape-enum-wide": meta(
    ["MP4-PCM-EXTRACT-007"],
    "pcm_decode_validation / decode_pcm_bytes / decode_pcm_sample_at / decode_pcm_integer_sample / decode_pcm_f32_sample / decode_pcm_f64_sample",
    "channels×frames∈{5,6} の bounded shape 列挙 wide 群 6 shape {(1,5)(5,1)(1,6)(6,1)(2,3)(3,2)} を layout-major に 6 proof（integer width8/16/24/32 と float width32/64 の 6 width × 同一 wide shape 群、各々 concrete layout で decode）。data は 8 値 alphabet の symbolic byte 列で integer は 24 byte storage・float は WIDTH×6 sample storage、signed/big_endian は symbolic（float は signed=true 固定）",
    "decode_pcm_bytes の pcm_decode_validation→sample_count 確定→0..sample_count 順次 decode→SampleFormat 導出。shape proof は 1 proof あたり 1 width の concrete layout を wide 6 shape ごとに直列に呼び、samples.len()=channels×frames・samples[frame×channels+channel] の per-sample bit・SampleFormat label（float は NaN 分類も）を独立 oracle と照合。unwind は proof ごとに 12。channels×frames>6 の shape・channels≥7・frames≥7・product>6 内部形状・任意長 stream・symbolic layout field・全 byte domain・error 経路 reason text を含まない",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "decode_pcm_bytes shape enum wide 群の 6 harness",
      "shape proof は 6 width × wide 6 shape（channels×frames∈{5,6}）の受理と per-position sample bit・SampleFormat label を照合。product≤4 の shape は mp4-pcm-decode-shape-enum（(2,2) は mp4-pcm-decode）が所有",
      "production decode_pcm_bytes 合成 seam。scalar per-sample 変換は mp4-pcm-extraction/mp4-pcm-float-conversion、stereo 2 frame の stream-order は mp4-pcm-decode、prefix step connection は mp4-pcm-connection が所有",
    ],
    "pcm_decode_validation が production decode_pcm_bytes から呼ばれ、shape proof が同じ production decode_pcm_bytes を直接呼ぶこと。sample_index=frame×channels+channel の index 対応は独立 C5 整数算術モデルと接続する",
    [
      "channels×frames>6 の shape・channels≥7・frames≥7・product>6 内部形状（(2,4)(3,3)(4,2) 等）への一般化",
      "任意長/大容量 stream・multi-chunk end-to-end materialization",
      "data byte の全 256 値 domain（alphabet 8 値に限定）・symbolic layout field",
      "decode_pcm_bytes error 経路の UnsupportedWidth reason text 形式検証（format! 構築は solver budget リスクで未証明。MidSample/MidFrame static reason text・accept 境界・SampleFormat label は mp4-pcm-decode-error が所有、受理判定 classifier は mp4_decode_pcm_validation_bounded_exact が所有）",
      "C1/C2 任意長 production connection・parser integration whole-call",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-decode-shape-enum-wide/",
    "decode_pcm_integer_sample の endian dispatch を反転する production mutation を wide domain（channels×frames∈{5,6}・最大 6 sample）の integer width16/24/32 の 3 件が VERIFICATION:- FAILED で検出（big_endian symbolic のため wire byte 順が逆転）。width8 の 1 件は 1 byte sample で endian が値に影響しないため Pass、float proof 2 件は dispatch 外のため Pass のまま。byte-for-byte revert 後に 6/6 が再 Pass。",
  ),
  "mp4-pcm-decode-error": meta(
    ["MP4-PCM-EXTRACT-007"],
    "pcm_decode_validation / decode_pcm_bytes",
    "channels{0,1,2,3} × data_len{0,W-1,W,W+1,CW-1,CW,CW+W,2CW,2CW+W,3CW,3CW+W,4CW}（重複除去、最大 12W=96 byte、accept 最大 4 frame）の concrete zero byte 列。width は integer 8/16/24/32・float 32/64 の 6 concrete layout。integer は signed/big_endian symbolic、float は signed=true・big_endian symbolic",
    "decode_pcm_bytes の pcm_decode_validation→Accept/MidSample/MidFrame 分類→MediaError/Ok 返却の写像を独立 oracle と照合。Accept は samples.len()=data_len/width と SampleFormat label、MidSample/MidFrame は Malformed variant と static reason text の exact 一致を照合。unwind は proof ごとに 48（30 byte reason literal の memcmp 走査が支配的。shape 反復 4・len 反復 ≤12・decode sample 反復 ≤12 より深い）",
    "assume・fmt/alloc/IO stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "decode_pcm_bytes error/accept 境界の 6 harness",
      "width は concrete、channels は {0,1,2,3}、data_len は frame 幅由来の bounded 代表長（accept は最大 4 frame）。byte 値は concrete 0 で、error 経路は data を読まず、accept 経路の per-sample 値は本 group の照合対象外",
      "production decode_pcm_bytes 合成 seam の validation→error mapping。scalar 変換・shape 値・parser integration を除外",
    ],
    "pcm_decode_validation が production decode_pcm_bytes から呼ばれ、proof が同じ production decode_pcm_bytes を直接呼ぶこと。分類期待値は既存 expected_decode_pcm_validation 独立 oracle を再利用する",
    [
      "channels≥4 の (channels,data_len) 組合せへの一般化（channels{0..7}×frames≤4 の全面拡張は canary で 600 秒 timeout を実測）・5 frame 以上の data_len 組合せへの一般化",
      "任意長/大容量 stream・multi-chunk end-to-end materialization",
      "data byte の全 256 値 domain・symbolic layout field",
      "channels×frames>6 shape の per-sample wire value 保証（product 5..=6 の bounded shape は mp4-pcm-decode-shape-enum-wide が所有。本 group の accept case は samples.len() と SampleFormat label のみ照合）",
      "decode_pcm_bytes UnsupportedWidth 経路の InputUnavailable reason text（format! 構築は solver budget リスクで未証明。受理判定は mp4_decode_pcm_validation_bounded_exact、MidSample/MidFrame static reason text は本 group が所有）",
      "C1/C2 任意長 production connection・parser integration whole-call",
      "compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-decode-error-wide/",
    "decode_pcm_bytes の MidSample/MidFrame static reason literal を相互に swap する production mutation を wide domain（channels{0,1,2,3}×frames≤4・data_len≤96 byte）の 6 proof 全件が VERIFICATION:- FAILED で検出（reason text assertion failure）。byte-for-byte revert 後に 6/6 が再 Pass。初出の frames≤2・data_len≤48 byte domain での同 mutation 検出は evidence/al274-mp4-pcm-decode-error/ を参照",
  ),
  "mp4-pcm-float-conversion": meta(
    ["MP4-PCM-EXTRACT-007"],
    "decode_pcm_f32_sample / decode_pcm_f64_sample",
    "[u8; 4] / [u8; 8] の全 bit pattern と全 bool endian。f64 は NaN を含む wire bit 同一性、f32 は非 NaN の widened bit 同一性と NaN 分類",
    "固定 byte storage。oracle の反復は 4 / 8 回、unwind は 5 / 9",
    "assume・stub・proof-only production 置換なし。unwinding assertions 有効",
    [
      "float 幅別 2 harness",
      "分割なし。各幅で全 byte pattern × 全 endian",
      "production scalar helper。slice 変換、sample loop と parser integration を除外",
    ],
    "decode_pcm_bytes の float 分岐が幅ごとに同じ production helper を呼ぶこと",
    [
      "f32 NaN sign/payload/quiet bit",
      "float frame alignment/interleaving",
      "任意長 Vec/stream と multi-chunk",
      "parser integration / compressed codec semantics",
      "diagnostics/I/O/allocation",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-mp4-pcm-float-conversion-proof/",
    "各幅の big-endian 分岐を little-endian 読み取りに置換すると、両 proof が独立 oracle の assertion で失敗した。",
  ),
  "avi-movi-tag": meta(
    ["AVI-MOVI-003"],
    "avi_movi_packet_tag",
    "full [u8;4] chunk id の全 2^32 bit pattern",
    "反復なし",
    "assume・stub なし",
    [
      "single tag proof",
      "full fixed 4 byte input",
      "production tag decision helper。body/chunk boundary/timing を除外",
    ],
    "movi loop が Chunks::next の id をそのまま helper へ渡すこと",
    [
      "packet body boundary",
      "nested LIST/rec semantics",
      "stream declaration/existence",
      "timing accumulation",
      "PCM/video decode",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-movi-tag-proof/",
    "stream number の tens/ones を入れ替える mutationを検出。",
  ),
  "avi-movi-composition": meta(
    ["AVI-MOVI-003"],
    "avi_movi_entry_decision",
    "full [u8;4] chunk id と exact list-type view Option<[u8;4]>",
    "1 entry decision。反復なし",
    "assume・stub なし。list-type view は exact reparameterization",
    [
      "single entry composition proof",
      "fixed id/list-type view",
      "production decision helper。scan/body/Vec/walker を除外",
    ],
    "movi loopが decision helperへ id/list-type viewを渡し、collect/skip/stop を複製しないこと",
    [
      "finite iteration",
      "entry ordering",
      "Vec accumulation",
      "body slice/lifetime",
      "outer walker",
      "timing/PCM/video",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-movi-composition-proof/",
    "short LIST type arm を Ignore へ変える mutationを検出。",
  ),
  "avi-movi-scan": meta(
    ["AVI-MOVI-003"],
    "avi_movi_scan_step / avi_movi_entry_decision",
    "固定 3 件の symbolic direct child entry 列。各 entry は full [u8;4] idと exact list-type view",
    "N=3 finite model。N+1 件以上と unbounded termination は未証明",
    "assume・stub なし",
    [
      "scan collection bounded model 1 harness",
      "entry数だけ固定、entry content は full symbolic",
      "production scan-step composition。実 Vec/outer walker/body lifetime を除外",
    ],
    "production movi loop が avi_movi_scan_step を通して collect/skip/stop へ写像すること",
    [
      "4件以上",
      "無制限 iteration",
      "実 Vec accumulation",
      "body slice/lifetime",
      "nested walker",
      "timing/PCM/video",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-movi-scan-proof/",
    "Packet arm を Skip へ変える mutationを検出。",
  ),
  "avi-stream-kind": meta(
    ["AVI-STREAM-002", "AVI-MOVI-003"],
    "stream type/kind classification helpers",
    "固定 3 件の symbolic declared stream type table、full usize stream number、full [u8;2] kind",
    "N=3 fixed table。longer table/dynamic Vec は未証明",
    "assume・stub なし",
    [
      "stream existence/kind classification 1 harness",
      "table長だけ固定、type/kind bit pattern は full",
      "production classification/predicate seam。declaration correspondence/timing/decode を除外",
    ],
    "packet_ticks/stream_timings/first stream selection/audio/video filter が同じ helper/predicateを使うこと",
    [
      "longer stream table",
      "strl ordering/missing strh",
      "full declaration correspondence",
      "packet payload",
      "timing accumulation",
      "PCM/video decode",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-stream-kind-proof/",
    "pc を video-frame kind role へ誤って含める mutationを検出。",
  ),
  "avi-strh-declaration": meta(
    ["AVI-STREAM-002"],
    "parse_strh length predicate/fixed-prefix extraction",
    "full usize body_len と fixed [u8;48] symbolic prefix",
    "fixed prefix 48 byte。trailing payloadは型上観測しない exact reparameterization",
    "assume・stub なし",
    [
      "single declaration extraction proof",
      "body length full scalar + fixed prefix",
      "production strh extraction seam。Vec copy/walker/timing/decodeを除外",
    ],
    "parse_strh が同じ predicate/helperで StreamHead へ写すこと",
    [
      "strf parsing",
      "strl ordering/missing strh",
      "任意長 body composition",
      "実 Vec<StreamHead>",
      "timing/PCM/video",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-strh-declaration-proof/",
    "scale の LE byte offset を 1 byte ずらす mutationを検出。",
  ),
  "avi-strf-declaration": meta(
    ["AVI-STREAM-002", "AVI-VIDEO-006"],
    "video strf BITMAPINFOHEADER extraction",
    "full usize body_len と fixed [u8;40] symbolic prefix",
    "fixed prefix 40 byte。trailing payloadは型上観測しない",
    "assume・stub なし",
    [
      "single video strf extraction proof",
      "body length full scalar + fixed prefix",
      "production video metadata extraction seam。strf presence/copy/ordering/decode suitabilityを除外",
    ],
    "video_info が同じ predicate/helperで VideoInfo へ写すこと",
    [
      "strf presence/copy/ordering",
      "missing/empty semantics",
      "codec rendering",
      "decode suitability",
      "PCM/timing",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-strf-declaration-proof2/",
    "width の LE byte offset を 1 byte ずらす mutationを検出。",
  ),
  "avi-strf-audio-declaration": meta(
    ["AVI-STREAM-002", "AVI-PCM-005"],
    "WAVEFORMATEX fixed-prefix extraction / parse_fmt",
    "full usize body_len と fixed [u8;16] symbolic prefix",
    "fixed prefix 16 byte。cbSize/extensionは型上観測しない",
    "assume・stub なし",
    [
      "single audio strf extraction proof",
      "body length full scalar + fixed prefix",
      "production WAVEFORMATEX structural extraction seam。semantic validation/PCM decodeを除外",
    ],
    "decode_waveformatex/probe が parse_fmtを通して同じ extraction helperを使うこと",
    [
      "unsupported tag/zero parameter/inconsistent rate validation",
      "wb scan/concatenation",
      "PCM sample decode",
      "任意長 body composition",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-strf-audio-proof/",
    "sample_rate の LE byte offset を 1 byte ずらす mutationを検出。",
  ),
  "format-signature": meta(
    ["WAV-SIG-001", "MP4-SIG-001"],
    "format signature decision helper / detect_format shell",
    "full usize lengthと fixed symbolic [u8;12] prefix。len <8/8..11/>=12、RIFF/WAVE/AVI/ftyp exact complement",
    "prefix 12 byte。len 12/13 shell matrixは接続証拠で、任意長 shell copy compositionは未証明",
    "assume・stub なし。short input fillerは symbolicのまま",
    [
      "single exact decision proof",
      "length full scalar + fixed prefix",
      "production signature decision helper。decode capability/container parseを除外",
    ],
    "public detect_format shellが同じ decision helperを使うこと",
    [
      "decode capability",
      "free/mdat 先頭 MP4",
      "任意長 shell copy composition",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-format-signature-proof/",
    "unknown RIFF formを ftyp fallbackへ誤って落とす mutationを検出。",
  ),
  "avi-strf-capture": meta(
    ["AVI-STREAM-002"],
    "strl entry classification/capture/materialize helpers",
    "full id classification、固定 3 entry ordering、payload length {0,1,2}/storage [u8;2] materialize",
    "3 entry、2 byteまで。4+ entry、len 3+、任意長 Vec は未証明",
    "assume・stub なし",
    [
      "classification/ordering/materialize の 3 harness",
      "entry数とpayload長だけ固定、id/byte contentは symbolic",
      "production capture seam。walker/error precedence/full declaration correspondenceを除外",
    ],
    "avi_layout inner loopが全 entryを scan orderで capture helperへ通し、loop外で materializeすること",
    [
      "4+ entries",
      "len 3+ copy",
      "任意長 body slice/Vec growth",
      "Chunks iterator/error precedence",
      "missing-vs-empty product semantics",
      "decode correctness",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-strf-capture-proof/",
    "last-write-winsをfirst-write-winsへ変える mutationを ordering proofが検出。",
  ),
  "avi-wb-concatenation": meta(
    ["AVI-PCM-005"],
    "avi_first_stream_of_class / avi_selected_audio_pcm",
    "固定 3 stream/3 packet、body length {0,1,2}、実在 byteは全 bit pattern",
    "3 stream/3 packet、0..2 byte。4+ table/packet、3+ byte、任意長 copyは未証明",
    "assume・stub なし。class/index/kind は全射 quotient",
    [
      "single bounded concatenation proof",
      "table/packet/body lengthを固定、type/index/kind/contentは symbolic",
      "production first-audio selection/copy loop。walker/missing-empty semantics/PCM conversionを除外",
    ],
    "decode_layout が使う first selectionと同じ avi_selected_audio_pcm を proofが呼ぶこと",
    [
      "4+ streams/packets",
      "3+ byte body",
      "任意長 slice/Vec growth",
      "walker/error precedence",
      "missing-vs-empty semantics",
      "PCM conversion",
      "timing/video/MP4",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-wb-concatenation-proof/",
    "packet iterationをreverseへ変える mutationを検出。",
  ),
  "avi-pcm-integration": meta(
    ["AVI-PCM-005"],
    "decode_layout → decode_first_avi_audio → decode_waveformatex",
    "整数4幅の全 sample bit pattern、float32/64 各4値、空の strf × 音声 stream 有無 × absent/empty wb",
    "成功は固定2 stream・4 packet と mono 1 sample。異常は1 stream・最大1 packet。各600秒、ピーク RSS 4 GiB 未満",
    "assume・stubなし。selectorは明示した有限領域を全射で選択",
    [
      "整数・float・error precedence",
      "成功の有効 sample と空 wb の優先を分離。非空 payload の異常競合は native test",
      "parse済み stream/packet から実 WAV decoder まで。公開 parserの観測は native test",
    ],
    "同じ first-audio index で strf と wb を選び、非空時に実 decoder を呼ぶ。空時は strf より先に capability failure",
    [
      "この group は mono 1 sample。固定 stereo の Float32 NaN 接続は avi-pcm-nan",
      "float 全域・非空 payload の error precedence の形式検証 (NotRun)",
      "任意長 copy・一般の Vec growth・parser integration と whole-call symbolic proof (Deferred)",
    ],
    "evidence/al274-avi-pcm-conversion-proof/",
    "Kani が空 wb の error kind 変更を検出。native oracle が選択済み format の取り違えと空 wb guard 欠落を検出。復元後に再実行。",
  ),
  "avi-pcm-nan": meta(
    ["AVI-PCM-005"],
    "decode_first_avi_audio → decode_waveformatex → Float32 decode",
    "最初の左 channel に全 Float32 NaN 語。残りの位置は −0、+1.5、−∞",
    "1 audio stream、2 wb packet、stereo 2 frame。unwind 18、600 秒、4 GiB 未満",
    "NaN の仮数部 nonzero のみ assume。正負の signaling/quiet の到達を cover。stub なし",
    ["固定 stereo 接続", "符号と仮数は任意", "parse 済み packet から実 WAVEFORMATEX decoder まで"],
    "wb の順序、Float32 strf と frame/channel の位置、NaN 分類と固定非 NaN 語を照合",
    ["任意形状・任意位置の NaN・全非 NaN 入力", "parser 全体の形式証明と任意長"],
    `${nanEvidence}/`,
    "NaN→0 を native と Kani の分類 oracle が検出。SHA-256 一致で復元を確認し再実行。",
  ),
  "avi-strh-presence": meta(
    ["AVI-STREAM-002"],
    "strh presence step / parse_strh composition",
    "固定 3 entry。各位置に Other/正常48byte strh/不正47byte strhを独立配置",
    "3 entry representative composition。任意 tag/payload/任意個strlは未証明",
    "assume・stub なし。unwinding assertions 有効",
    [
      "presence/first-invalid composition 1 harness",
      "entry数と代表 classに限定し、strh prefix structural validityを合成",
      "production presence step。実 walker/full declaration/timing/PCMを除外",
    ],
    "avi_layout の strl loopが parse_strh error precedenceと presence を productionどおり組み合わせること",
    [
      "任意 tag/length/payload",
      "実 walker",
      "任意個数 strl",
      "full declaration correspondence",
      "timing/PCM",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-strh-presence-proof/",
    "既に presence がある場合に parse_strh failureを無視する mutationを検出。",
  ),
  "avi-clock-start": meta(
    ["AVI-TIME-004"],
    "avi_stream_start_tick",
    "full u32 dwStart/dwScale 入力対",
    "反復なし",
    "assume・stub・bound なし",
    [
      "single scalar arithmetic proof",
      "full u32 scalar product",
      "production start tick arithmetic。remainder/accumulation/stream separationを除外",
    ],
    "packet_ticks が avi_stream_start_tick を初期 tickとして使うこと",
    [
      "remainder",
      "packet increment/accumulation",
      "stream separation",
      "PCM/parser 全体",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-clock-start-proof/",
    "overflowするi64積をwrappingで許す mutationを検出。",
  ),
  "avi-clock-advance": meta(
    ["AVI-TIME-004"],
    "crates/al-media/src/avi.rs tick_advance",
    "full u32 dwScale/dwSampleSize/payload length。sampled 側の初期 remainder は dwSampleSize 未満の全 u128 値(caller の事前条件)、unsampled 側は読まれない length/remainder の全値",
    "反復なし。1 packet の scalar arithmetic のみ",
    "assume は remainder < dwSampleSize の caller 事前条件のみ。stub・proof-only production 置換なし",
    [
      "dwSampleSize != 0 / == 0 の exact complement 2 harness",
      "payload length は AVI chunk size 由来の全 u32。全 usize へは広げない",
      "production tick_advance を直接呼ぶ。multi-packet accumulation/stream separation/start tick 合成を除外",
    ],
    "packet length が Chunks/avi_chunk_step の u32 chunk size 由来であること。remainder が packet_ticks で 0 初期化され毎回 dwSampleSize 未満へ正規化されること。start tick との 1 packet 合成は avi-clock-composition proof、複数 packet 累積・stream 分離は未証明 scope と proptest integration に残る",
    [
      "複数 packet の累積 invariant",
      "stream separation",
      "start tick との合成",
      "parser integration",
      "PCM/video",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-clock-advance-proof/",
    "remainder carryを外す mutationを検出。byte-for-byte revert 後の lane で再 Pass。",
  ),
  "avi-clock-composition": meta(
    ["AVI-TIME-004"],
    "crates/al-media/src/avi.rs avi_stream_clock_initial / avi_stream_clock_step",
    "initial は full u32 dwStart/dwScale。sampled step は full u32 dwScale/dwSampleSize/payload length、full i64 current tick、内部事前条件 remainder < dwSampleSize を満たす全 remainder。unsampled step は full u32 dwScale、full i64 current tick、読まれない payload length/remainder",
    "反復なし。初期化と 1 packet state composition のみ",
    "assume は sampled pre-state remainder < dwSampleSize の内部 state 事前条件のみ。stub・proof-only production 置換なし",
    [
      "initial/sampled/unsampled exact complement の 3 harness",
      "payload length は AVI chunk size 由来の全 u32。current tick は非負 invariant へ narrow しない full i64",
      "production packet_ticks が使う scalar state seam。multi-packet accumulation/stream separation/parser integrationを除外",
    ],
    "packet_ticks が avi_stream_clock_initial/step を呼び、AviStreamClockError を既存 malformed reason へ 1 箇所で写像すること。tick_advance の scalar error 化は private seam の移行であり、公開 error 文言と precedence を変えない",
    [
      "複数 packet の accumulation invariant",
      "任意長 packet 列の termination/overflow invariant",
      "stream separation/interleaving",
      "parser integration",
      "PCM/video",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-clock-composition-proof/",
    "post-state 更新の checked_add を wrapping_add へ変える mutationを sampled/unsampled step proof が検出。byte-for-byte revert 後の lane で再 Pass。",
  ),
  "avi-clock-accumulation": meta(
    ["AVI-TIME-004"],
    "crates/al-media/src/avi.rs avi_stream_clock_step",
    "two-packet unsampled は full u32 dwScale と 2 packet 分の full u32 payload length、full i64 current tick、full u128 remainder。sampled remainder-domain は full u32 dwScale/dwSampleSize/payload length、full i64 current tick、内部事前条件 remainder < dwSampleSize を満たす全 remainder",
    "two-packet unsampled は反復なしの 2 step state composition。sampled remainder-domain は 1 step の post-condition のみ",
    "assume は sampled pre-state remainder < dwSampleSize の内部 state 事前条件のみ。stub・proof-only production 置換なし",
    [
      "unsampled 2-packet composition + sampled remainder-domain の 2 harness",
      "payload length は AVI chunk size 由来の全 u32。current tick は非負 invariant へ narrow しない full i64",
      "production packet_ticks が使う scalar state seam。sampled 2-packet 合成・3 packet 以上の任意長 accumulation・stream separation/parser integration を除外",
    ],
    "packet_ticks が stream ごとに avi_stream_clock_initial/step を packet 順に呼び、成功時だけ clock state を commit し、AviStreamClockError を既存 malformed reason へ写像すること。sampled step の post-remainder < dwSampleSize 正規化が次 packet の事前条件を再成立させること",
    [
      "sampled 2-packet 合成（600 秒 budget を 3 solver で超過実測、ClockAdvance 経路を保持する full u32 領域では証明不能）",
      "3 packet 以上の任意長 packet 列の accumulation invariant・termination/overflow invariant",
      "packet_ticks/stream_timings の Vec commit・stream separation/interleaving",
      "parser integration",
      "PCM/video",
      "I/O/allocation/diagnostic",
      "公開 API 全体 no-panic",
    ],
    "evidence/al274-avi-clock-accumulation-proof/",
    "avi_stream_clock_step の remainder carry を断つ mutation（clock.remainder の代わりに 0 を seed）を two-packet unsampled proof が検出。byte-for-byte revert 後の lane で再 Pass。",
  ),
};

const floatOrderMeta = meta(
  ["MP4-PCM-EXTRACT-007"],
  "decode_pcm_bytes fixed stereo/two-frame float stream",
  "Float32 16 byte / Float64 32 byte。2 channel × 2 frame、各バイトは独立に {00,01,7f,80,fe,ff,55,aa}、endian は全 bool、signed=true、rate=48000",
  "4 sample。production ループ 4 回、oracle の整数組み立て 4/8 回、unwind 5/9",
  "assume・stub・proof-only production 置換なし。unwinding assertions 有効、NaN 除外なし",
  [
    "float 幅別 2 harness、mp4-pcm-decode の 7 件中 2 件",
    "幅で互いに素に分割。各幅の全 alphabet 組合せと両 endian を照合",
    "production decode_pcm_bytes で幅別 dispatch、型ラベル、要素数、各 frame/channel の値または NaN 分類を照合",
  ],
  "C4/C5 fixed small: 受理幅と宣言の endian で production scalar helper に接続し、frame * 2 + channel に対応する wire offset の値を照合する。mp4_pcm_float32_sample_exact / mp4_pcm_float64_sample_exact が固定幅全 wire bits の scalar correctness を担う",
  [
    "alphabet 外の stream byte 組合せ",
    "NaN 同士の区別と stream の NaN bit 同一性",
    "mono/3+ channel、1/3+ frame、任意長 Vec/stream、multi-chunk",
    "C1/C2 任意長接続、parser integration/C6、compressed codec semantics",
    "diagnostics/I/O/allocation、公開 API 全体 no-panic",
  ],
  floatOrderEvidence,
  "production の float sample 順反転を新 proof が検出。byte-for-byte revert 後の lane で再 Pass。",
);

const legacyProperty = {
  decode_wav_never_panics_signed: ["WAV-CORRUPT-011"],
  wav_frame_count_never_panics_signed: ["WAV-CORRUPT-011"],
  read_wav_range_never_panics_signed: ["WAV-RANGE-008", "WAV-CORRUPT-011"],
  wav_reads_never_panics_unsigned: ["WAV-CORRUPT-011"],
  writer_round_trip_pcm_s16: ["WAV-ROUNDTRIP-010"],
  writer_round_trip_pcm_s24: ["WAV-ROUNDTRIP-010"],
  writer_round_trip_pcm_s32: ["WAV-ROUNDTRIP-010"],
  writer_round_trip_float32: ["WAV-ROUNDTRIP-010"],
  writer_round_trip_float64: ["WAV-ROUNDTRIP-010"],
  mp4_never_panics_ftyp_signed: ["MP4-CORRUPT-010"],
  avi_never_panics_riff_signed: ["AVI-CORRUPT-009"],
  containers_never_panics_unsigned: ["MP4-CORRUPT-010", "AVI-CORRUPT-009"],
  detect_format_signature_rules: ["WAV-SIG-001", "MP4-SIG-001"],
  mp4_writer_output_decodes: ["MP4-ROUNDTRIP-009"],
  avi_writer_output_decodes: ["AVI-ROUNDTRIP-008"],
  mutated_mp4_never_panics: ["MP4-CORRUPT-010"],
  truncated_mp4_never_panics: ["MP4-CORRUPT-010"],
  mutated_avi_never_panics: ["AVI-CORRUPT-009"],
  truncated_avi_never_panics: ["AVI-CORRUPT-009"],
};
const legacyTrialCost = {
  decode_wav_never_panics_signed: {
    observed_elapsed_ms: 1265000,
    peak_observation: "3.8 GiB symex中 sample",
  },
  wav_frame_count_never_panics_signed: {
    observed_elapsed_ms: 632000,
    peak_observation: "2.6 GiB symex中 sample",
  },
  read_wav_range_never_panics_signed: {
    observed_elapsed_ms: 1267000,
    peak_observation: "3.6 GiB symex中 sample",
  },
  wav_reads_never_panics_unsigned: {
    observed_elapsed_ms: 949000,
    peak_observation: "3.1 GiB symex中 sample",
  },
  writer_round_trip_pcm_s16: {
    observed_elapsed_ms: 632000,
    peak_observation: "2.2 GiB symex中 sample",
  },
  writer_round_trip_pcm_s24: {
    observed_elapsed_ms: 632000,
    peak_observation: "2.2 GiB symex中 sample",
  },
  writer_round_trip_pcm_s32: {
    observed_elapsed_ms: 631000,
    peak_observation: "2.1 GiB symex中 sample",
  },
  writer_round_trip_float32: {
    observed_elapsed_ms: 947000,
    peak_observation: "2.4 GiB symex中 sample",
  },
  mp4_writer_output_decodes: {
    observed_elapsed_ms: 1265000,
    peak_observation: "4.5 GiB symex中 sample",
  },
  truncated_mp4_never_panics: {
    observed_elapsed_ms: 948000,
    peak_observation: "2.5 GiB symex中 sample",
  },
  truncated_avi_never_panics: {
    observed_elapsed_ms: 948000,
    peak_observation: "2.9 GiB symex中 sample",
  },
  containers_never_panics_unsigned: {
    observed_elapsed_ms: 949000,
    peak_observation: "2.3 GiB symex中 sample",
  },
  mutated_mp4_never_panics: {
    observed_elapsed_ms: 1266000,
    peak_observation: "2.4 GiB symex中 sample",
  },
  mutated_avi_never_panics: {
    observed_elapsed_ms: 1266000,
    peak_observation: "2.9 GiB symex中 sample",
  },
  avi_writer_output_decodes: {
    observed_elapsed_ms: 1267000,
    peak_observation: "3.9 GiB symex中 sample",
  },
  detect_format_signature_rules: {
    observed_elapsed_ms: 55000,
    peak_observation: "0.03 GiB",
    legacy_pass: true,
  },
};
const legacyRows = new Set(Object.keys(legacyProperty));

const rows = [];
for (const harness of harnesses) {
  if (legacyRows.has(harness)) {
    const isDetect = harness === "detect_format_signature_rules";
    rows.push({
      harness,
      property_ids: legacyProperty[harness],
      production_subject: harness.includes("writer")
        ? "legacy symbolic writer output decode whole-call"
        : harness.includes("detect_format")
          ? "legacy detect_format signature rules"
          : "legacy whole-call parser/no-panic harness",
      canonical_classification: "legacy inventory",
      requirement_state: isDetect ? "Required" : "Deferred",
      verdict: isDetect ? "Pass" : "NotRun",
      assurance_kind: isDetect ? "Bounded Exhaustive" : "None",
      assurance_target: "implementation",
      input_state_domain:
        harness.includes("wav") || harness.includes("decode_wav")
          ? "48 byte fixed symbolic WAV入力またはwriter fixture"
          : "64 byte fixed symbolic container入力またはwriter fixture/mutation/truncation",
      bound: "legacy whole-call bounded input。timeout evidenceを proof 完了コストにしない",
      assume_stub:
        harness === "wav_reads_never_panics_unsigned" ||
        harness === "read_wav_range_never_panics_signed"
          ? "fmt_format_empty stub を含む条件付き境界。formatting/allocation/diagnostic内容は保証外"
          : "signed/unsigned input-domain splitは補集合分割。fmt/alloc stubのないものもwhole-call costでNotRun",
      boundary_split: {
        Harness: "entry point/signature class/encoding/mutation/truncationへの戦術分割",
        "Input Domain": "signed/unsignedまたはwriter fixture。mutation+truncation複合はproptest側",
        Boundary: "公開 API / writer output decode whole-call。parser・allocation・fmtを分離しない",
      },
      connection_conditions:
        "legacy inventoryとして記録するだけで、代替 local proof/proptestの保証へ自動接続しない。Required assuranceには使わない",
      unproven_scope: [
        "proof自体がtimeoutした範囲",
        "48/64byte外・長尺入力",
        "allocation/formatting/diagnostic",
        "公開 API 全体 no-panic",
      ],
      mutation_evidence: {
        status: "NotRun",
        summary:
          "legacy whole-call proofは実用予算内で verdictを返さず、oracle検出能力の canonical mutation evidenceはない。",
        evidence_path: "evidence/al274/verification.md",
      },
      rerun_group: null,
      evidence_path: "evidence/al274/verification.md",
      cost: {
        comparability: isDetect ? "partial" : "not-comparable",
        proof_elapsed_ms: null,
        proof_max_rss_kb: null,
        timeout_cap_ms: isDetect ? 300000 : 1500000,
        observed_trial_elapsed_ms: legacyTrialCost[harness]?.observed_elapsed_ms ?? null,
        observed_peak_memory: legacyTrialCost[harness]?.peak_observation ?? "欠測",
        rerun_cost: "現行形はRequired再実行対象外。timeout到達をproof costへ転記しない",
        note: isDetect
          ? "small legacy proofはPassだが、format_signature_detection_bounded_exactとは入力境界が違うため直接速度比較しない"
          : "1500秒/proof canonical laneでtimeout。wall clockはtimeout到達でありproof完了コストではない",
      },
      evidence_note: "evidence/al274/verification.md の trial/canonical timeout inventoryを引用",
    });
    continue;
  }
  const group = groupOf.get(harness);
  const m = harness.startsWith("mp4_decode_pcm_float_stream_order_")
    ? floatOrderMeta
    : groupMeta[group];
  const propertyIds =
    harness === "mp4_chunk_map_prefix_step_bounded_exact" &&
    !m.property_ids.includes("MP4-TABLE-005")
      ? [...m.property_ids, "MP4-TABLE-005"]
      : m.property_ids;
  const c = costByHarness.get(harness) ?? {};
  rows.push({
    harness,
    property_ids: propertyIds,
    production_subject: m.production_subject,
    canonical_classification: "canonical local",
    requirement_state: common.requirement_state,
    verdict: c.verdict ?? "NotRun",
    assurance_kind: common.assurance_kind,
    assurance_target: common.assurance_target,
    input_state_domain: m.input_state_domain,
    bound: m.bound,
    assume_stub: m.assume_stub,
    boundary_split: m.boundary_split,
    connection_conditions: m.connection_conditions,
    unproven_scope: m.unproven_scope,
    mutation_evidence: m.mutation_evidence,
    rerun_group: group,
    evidence_path: c.evidence_path ?? verdictPath[group],
    cost: {
      comparability: common.cost_comparability,
      proof_elapsed_ms: c.elapsed_ms ?? null,
      proof_max_rss_kb: c.max_rss_kb ?? null,
      raw_result: c.raw_result ?? "missing",
      timed_out: c.timed_out ?? null,
      rerun_cost: {
        group,
        selected_proofs: groupCost[group]?.selected_proofs ?? null,
        verified_proofs: groupCost[group]?.verified_proofs ?? null,
        total_elapsed_ms: groupCost[group]?.total_elapsed_ms ?? null,
        max_observed_rss_kb: groupCost[group]?.max_observed_rss_kb ?? null,
      },
      note: "同じ WSL/Kani/CBMC/ runner 条件の group内では比較できる。旧 whole-call timeoutや異なる cache 条件との速度比は計算しない",
    },
    evidence_note: `${m.evidence_dir} の boundary-analysis/verification/ledger に照合`,
  });
}

for (const row of rows) {
  if (row.rerun_group === "mp4-table-finite-shape") {
    const targetHarness =
      row.harness === "mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact";
    const freshPass = groupCost["mp4-table-finite-shape"]?.verdict === "pass";
    row.current_fresh_verdict = {
      status: freshPass ? "Pass" : targetHarness ? "NotRun" : "Pass",
      evidence_path:
        "evidence/al274-mp4-finite-shape-cost/regressions/mp4-table-finite-shape/verdict.json",
      summary: freshPass
        ? targetHarness
          ? "current implementation fresh lane verified this harness after semantic-preserving proof-cost decomposition: 128707 steps / 5989 VCC in the standalone target measurement, 47.657 s / 3514068 KiB standalone, and 160.363 s / 3511388 KiB in the canonical 6-proof group. This fixed-shape Pass is not arbitrary-length or Property-wide symbolic coverage by itself."
          : "current implementation fresh lane verified this harness in the mp4-table-finite-shape group. This harness-level Pass is not Property overall coverage closure by itself."
        : targetHarness
          ? "current implementation fresh lane is inconclusive: mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact did not reach a verification result. Timeout/incomplete solver evidence is not coverage."
          : "current implementation fresh lane verified this harness, but the finite-shape group remains NotRun because mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact did not reach a verification result. This harness-level Pass is not Property overall coverage closure.",
    };
    row.historical_evidence = {
      status: "Pass",
      evidence_path: "evidence/al274-mp4-table-residual-proof/kani-finite-shape/verdict.json",
      proof_elapsed_ms: targetHarness ? 35127 : null,
      proof_max_rss_kb: targetHarness ? 3610864 : null,
      group_total_elapsed_ms: 67644,
      group_max_observed_rss_kb: 3610864,
      note: "HISTORICAL pre-refactor evidence only; not a fresh verdict for the current implementation.",
    };
    row.evidence_note = freshPass
      ? targetHarness
        ? "current fresh verdict is Pass after removing the costly enum state representation while preserving the outer-loop seam; historical Pass/cost remains pre-refactor comparison evidence only. See evidence/al274-mp4-finite-shape-cost/."
        : "current harness verdict is Pass in the fresh finite-shape group. historical Pass/cost remains pre-refactor comparison evidence only; this harness alone is not Property overall coverage closure."
      : targetHarness
        ? "current fresh verdict is NotRun; historical Pass/cost is pre-refactor evidence only. finite-shape proof-cost decomposition remains incomplete."
        : "current harness verdict is Pass, but finite-shape group and MP4-TABLE-005 overall remain NotRun because the end-to-end finite-shape harness is inconclusive. historical Pass/cost is pre-refactor evidence only.";
  }
}

const classification = JSON.parse(
  fs.readFileSync("evidence/al274-boundary/classification.json", "utf8"),
);
const verdictOverride = {
  "WAV-SIG-001": "Pass",
  "WAV-RIFF-002": "Pass",
  "WAV-CHUNK-003": "Pass",
  "WAV-SCAN-004": "Pass",
  "WAV-FMT-005": groupCost["wav-fmt"]?.verdict === "pass" ? "Pass" : "NotRun",
  "WAV-PCM-LAYOUT-006": "Pass",
  "WAV-PCM-CONV-007": "NotRun",
  "WAV-RANGE-008": "Pass",
  "WAV-WRITER-009":
    groupCost["wav-writer-structure"]?.verdict === "pass"
      ? "Pass"
      : "Property Tested Pass / selective formal NotRun",
  "WAV-ROUNDTRIP-010": "NotRun",
  "WAV-CORRUPT-011": "Property Tested Pass / formal Deferred",
  "MP4-SIG-001": "Pass",
  "MP4-BOX-002": "Pass",
  "MP4-SCAN-003": "Pass",
  "MP4-STRUCT-004": "Property Tested Pass / formal Deferred",
  "MP4-TABLE-005": groupCost["mp4-table-finite-shape"]?.verdict === "pass" ? "Pass" : "NotRun",
  "MP4-PCM-DECL-006": "Pass",
  "MP4-PCM-EXTRACT-007": "local proof Pass / Property overall NotRun",
  "MP4-PARTIAL-008": "Property Tested Pass / formal Deferred",
  "MP4-ROUNDTRIP-009": "Property Tested Pass / formal Deferred",
  "MP4-CORRUPT-010": "Property Tested Pass / formal Deferred",
  "AVI-CHUNK-001": "Pass",
  "AVI-STREAM-002": "local proof Pass / Property overall NotRun",
  "AVI-MOVI-003": "local proof Pass / Property overall NotRun",
  "AVI-TIME-004": "local proof Pass / Property overall NotRun",
  "AVI-PCM-005": "local proof Pass / Property overall NotRun",
  "AVI-VIDEO-006": "Property Tested Pass / selective formal partial",
  "AVI-PARTIAL-007": "Property Tested Pass / formal Deferred",
  "AVI-ROUNDTRIP-008": "Property Tested Pass / formal Deferred",
  "AVI-CORRUPT-009": "Property Tested Pass / formal Deferred",
};
const proofByProperty = new Map();
for (const r of rows)
  for (const id of r.property_ids) {
    if (r.canonical_classification === "canonical local") {
      if (!proofByProperty.has(id)) proofByProperty.set(id, []);
      proofByProperty.get(id).push(r.harness);
    }
  }
const wavSharedDeferredResiduals = [
  "任意 channel/frame 数・任意長 sample 列・任意長 stream",
  "stream 層の full byte domain(alphabet 外 byte 値・symbolic content)",
  "dynamic Vec growth/allocation 一般",
  "parser integration whole-call/chunk scan integration",
  "diagnostics",
  "I/O",
  "allocation",
  "公開 API 全体 no-panic",
  "writer error/pad/backend 経路(write_samples length error・new parameter error・finish size limit・pad byte・Cursor 以外 backend・seek/write error)",
  "reader 方向の任意 byte 列入力(corruption/partial/unknown chunk 順序)",
];
const wavAcceptedNanResiduals = [
  "f32↔f64 precision conversion での NaN sign/payload/quiet bit の変化。NaN 分類は維持し、transparent same-format transfer へは適用しない",
];
const wavProductContractGaps = [
  "transparent same-format transfer API の不在。公開 API 設計と全 bit/frame/channel 順接続検証は Required/NotRun",
  "PcmU8/PcmS8 writer variant の不在",
];
const assuranceBoundaryCloseout = {
  "WAV-PCM-CONV-007": {
    evidence_path: "evidence/al274-wav-pcm-conv-assurance-boundary-closeout/closeout.md",
    runtime_assurance_delta: "none",
    proven_bounded_local: [
      "u8/s16/s24/s32/f32/f64 decode scalar helper: fixed byte storage 全 bit pattern",
      "s16/s24/s32/f32/f64 writer scalar encode: native-scale f64 全 bit pattern",
      "decode_samples 固定 stereo 2 frame × 6 layout stream-order(alphabet byte domain)と mid-frame reject",
      "decode_samples bounded shape enum: channels×frames≤8 grid のうち (2,2) を除く 19 shape × 全 6 supported layout concrete fmt と shape fault mid-frame edge。(2,2) は固定 stereo stream-order proof が所有し、合わせて全 20 shape",
      "decode_samples concrete representative mid-frame reject: channels{1,2,3}×6 layout、len=frame_bytes+1（frame_bytes=1 degenerate case を除く 17 case）",
      "WavWriter 固定 stereo 2 frame × 5 encoding stream-order",
    ],
    measured_infeasible: [
      "mono Ok-path symbolic bounded sample count decode(count∈[0,12]): width24 K=12/10/9 canary は 600 s timeout・RSS 約22〜29 GiB。K=9 per-width storage でも width8 は 556886 ms・約26 GiB で未完了 exit し、K=12 目標は viable でなかった",
      "symbolic bounded data length: symbolic slice offset cost が 4 GiB budget を超えたため concrete representative reject(len=frame_bytes+1)に限定",
      "symbolic fmt field の decode_samples 統合: is_multiple_of(block_align) の symbolic divisor が solver timeout",
      "unsupported fmt の decode_samples 統合拒否: format! reason が 600 s・約4.6 GiB",
    ],
    deferred: [
      "channels×frames>8 の追加 shape enumeration(product 9..=10 fallback を含む。production decode loop に channel/frame shape 分岐がなく限界効用が低い)",
      "concrete invalid-layout variant matrix(ZeroLayout/BlockAlignMismatch/ByteRateMismatch)の sample_layout/decode_samples 統合 propagation。validate_wav_sample_layout scalar exact complement、sample_layout error mapping、zero sample_rate/block_align mismatch の parser-level malformed 例は既存 native unit regression が所有するが、decode_samples を通る formal proof/exact reason matrix は未所有",
      ...wavSharedDeferredResiduals,
    ],
    accepted_residual: wavAcceptedNanResiduals,
    product_contract_gap: wavProductContractGaps,
    required_notrun: [
      "WAV-PCM-CONV-007 overall は Required/NotRun",
      "transparent transfer 公開 API の設計と接続検証は Required/NotRun",
      "任意長 production 対応は Required/NotRun。whole-call symbolic proof で直接閉じる範囲は Deferred に分類する",
    ],
  },
  "WAV-ROUNDTRIP-010": {
    evidence_path: "evidence/al274-wav-pcm-conv-assurance-boundary-closeout/closeout.md",
    runtime_assurance_delta: "none",
    proven_bounded_local: [
      "WavWriter 固定 stereo 2 frame × 5 encoding stream-order",
      "WavWriter→decode_wav fixed stereo round-trip: s16/s24/s32/f32 は 2 frame、f64 は 1 frame、5 encoding",
    ],
    measured_infeasible: [
      "f64 stereo 2 frame round-trip(4 samples・256 symbolic bit): 600 s timeout。stereo 1 frame は Pass",
    ],
    deferred: [
      "channels×frames>8 の追加 shape enumeration(product 9..=10 fallback を含む。同じ decode path の反復で限界効用が低い)",
      ...wavSharedDeferredResiduals,
    ],
    accepted_residual: wavAcceptedNanResiduals,
    product_contract_gap: wavProductContractGaps,
    required_notrun: [
      "WAV-ROUNDTRIP-010 overall は Required/NotRun",
      "transparent transfer 公開 API の設計と接続検証は Required/NotRun",
      "任意長 production 対応は Required/NotRun。whole-call symbolic proof で直接閉じる範囲は Deferred に分類する",
    ],
  },
};
const requiredAssuranceOverride = {
  "WAV-ROUNDTRIP-010": "Property Tested primary + selective Bounded Exhaustive",
};
const methodOverride = {
  "WAV-PCM-CONV-007": "Kani bounded local conversion + proptest round-trip",
  "WAV-ROUNDTRIP-010": "proptest primary + bounded Kani round-trip selective local",
};
function closeoutUnproven(closeout) {
  return [
    ...closeout.measured_infeasible.map((item) => `Measured-infeasible: ${item}`),
    ...closeout.deferred.map((item) => `Deferred: ${item}`),
    ...closeout.required_notrun.map((item) => `Required/NotRun: ${item}`),
  ];
}

function allocationFor(id) {
  if (id === "AVI-PCM-005") {
    return {
      kani_exhaustive_scope:
        "固定 WAVEFORMATEX、wb 連結、mono 1 sample の接続に加え、stereo 2 frame の最初の左 channel の全 Float32 NaN 語を照合する",
      bounded_model_scope:
        "parse 済み 2 stream・4 packet の mono 成功領域、1 stream・2 packet の stereo 成功領域、および固定異常領域で実 decoder を通す",
      proptest_integration_scope:
        "AVI round-trip/partial ingest proptest。公開 decoder の固定例で失敗分類・文言、video/timing 保持、Float32 stereo 10 frame の分類と順序を照合する",
      lean_candidate_scope: "任意長の合成は今回の bounded proof の保証外",
      deferred_scope: "任意長 copy、一般の Vec growth、parser 全体の symbolic proof",
    };
  }
  if (id === "WAV-PCM-CONV-007") {
    const closeout = assuranceBoundaryCloseout["WAV-PCM-CONV-007"];
    return {
      kani_exhaustive_scope:
        "decode/encode scalar helper の全 bit pattern、decode_samples の固定 stereo 2 frame × 6 layout stream-order(alphabet byte domain)と mid-frame 拒否、decode_samples の bounded shape enum(channels×frames≤8 grid のうち (2,2) を除く 19 shape × 全 6 supported layout concrete fmt + shape fault mid-frame edge。(2,2) は固定 stereo stream-order proof が所有し、合わせて全 20 shape)、decode_samples の concrete representative bounded data length reject(channels{1,2,3}×6 layout・len=frame_bytes+1・frame_bytes=1 degenerate case を除く 17 case)、WavWriter の固定 stereo 2 frame × 5 encoding stream-order。writer→decode round-trip は WAV-ROUNDTRIP-010 が所有し、本 Property の接続証拠として参照する",
      bounded_model_scope:
        "decode_samples・WavWriter::write_samples の sample loop/frame interleave は stereo 2 frame・channels×frames≤8・全 6 layout concrete fmt・channels≤3 の representative reject に固定。mono Ok-path symbolic count・symbolic bounded length・symbolic fmt・unsupported fmt integration は measured-infeasible であり、channels×frames>8 の追加列挙と任意長/whole-call 領域は Deferred と分類する",
      proptest_integration_scope:
        "WavWriter→decode_wav round-trip と公開 reader/writer 接続の proptest・deterministic oracle が bounded domain 外を補完する",
      lean_candidate_scope: "任意長 stream・任意 channel/frame 数の帰納証明は本 slice で導入しない",
      deferred_scope: closeout.deferred.join("、"),
    };
  }
  if (id === "WAV-ROUNDTRIP-010") {
    const closeout = assuranceBoundaryCloseout["WAV-ROUNDTRIP-010"];
    return {
      kani_exhaustive_scope:
        "WavWriter→decode_wav の固定 stereo round-trip(s16/s24/s32/f32 は 2 frame・f64 は 1 frame)× 5 encoding(全 f64 bit pattern domain)で、decode_wav の parser plumbing と writer→reader の end-to-end 値合成を所有",
      bounded_model_scope:
        "channels=2・rate=48000・2-4 samples の固定小 stream(f64 は 600 秒 budget 収束のため 2 samples)。f64 stereo 2 frame domain は measured-infeasible、任意長・任意 channel/frame 数・error/backend/pad 経路は Deferred",
      proptest_integration_scope:
        "writer_output_round_trips_losslessly proptest が任意 params・任意長 sample の round-trip を補完し、deterministic Float32 NaN 例が分類を補完する",
      lean_candidate_scope: "任意長 stream・任意 channel/frame 数の帰納証明は本 slice で導入しない",
      deferred_scope: closeout.deferred.join("、"),
    };
  }
  if (id === "WAV-FMT-005" || id === "WAV-WRITER-009") {
    const fmt = id === "WAV-FMT-005";
    return {
      kani_exhaustive_scope: fmt
        ? "全 tag/presence/body length、固定16 byte fmt prefix 全 fields、required chunks の presence/zero channel/rate 優先と extent 透過保持"
        : "全5 encoding・全幅 channels/rate の parameter と固定44 byte header、全 u64 data length の finish/padding/size",
      bounded_model_scope:
        "反復なしの scalar/fixed prefix。公開 parser/writer 全体の symbolic proof へ拡張しない",
      proptest_integration_scope: fmt
        ? "0..12 chunks と unknown body 0..7 byte の生成 parser oracle、両順序/duplicate/presence/優先の native regression"
        : "既存 parameter/sample alignment/round-trip proptest と5 encoding × 0..3 sample の独立 wire oracle、error kind/message/優先の native regression",
      lean_candidate_scope: "任意回数 scan/sample loop の帰納証明は本 slice で導入しない",
      deferred_scope: groupMeta[fmt ? "wav-fmt" : "wav-writer-structure"].unproven_scope.join("、"),
    };
  }
  if (id === "MP4-PCM-EXTRACT-007") {
    return {
      kani_exhaustive_scope:
        "固定幅 scalar と range、validation/dispatch 算術、fixed stereo/two-frame ordering と decode_pcm_bytes の bounded channel/frame shape enum（channels×frames≤6 の concrete layout。product≤4 の 8 shape は mp4-pcm-decode-shape-enum、product 5..=6 の 6 shape は mp4-pcm-decode-shape-enum-wide が所有）と validation→MediaError 写像の bounded (channels{0,1,2,3}×data_len) sweep（static reason text・accept 境界・SampleFormat label）、C1 arbitrary-prefix unit transition と C1/C2/C5 の production seam prefix-transition（Pass は宣言済み領域のみ）",
      bounded_model_scope:
        "table/copy/frame の有限形状と prefix step、decode shape は channels×frames≤6、error sweep は channels≤3・frames≤4・data_len≤96 byte に固定。独立 C1/C2 モデルは任意位置の帰納義務、C5 モデルは整数算術を検査。production の 4+ entries・複数 chunk・大容量・channels×frames>6 は parser oracle/generated regression で補完する",
      proptest_integration_scope:
        "独立 oracle による stream/shape/順序に加え、実 parser の multi-description/track selection、最初の Ok 固定、unsupported/missing table observation、incomplete table の structural 分類を deterministic oracle で確認する。Fuzzing は異常入力探索。Required な形式的接続の代替にはしない",
      lean_candidate_scope:
        "Lean/cvc5: 任意長 prefix/連結/index の machine-check。C1 unit-list induction artifact は Pass、production caller 全体との cross-language equivalence は残る。TLA+: track 選択遷移",
      deferred_scope:
        "任意長 Vec の確保・I/O・診断・公開 API 全体 no-panic・圧縮 codec 復号の直接 whole-call proof は設計境界外",
    };
  }
  if (id === "MP4-TABLE-005") {
    return {
      kani_exhaustive_scope:
        "stts/ctts/PTS の fixed run-table arithmetic、spc 3/4・sizes len 3/4、stsc 3 entry・4 chunk・5 sample の fixed multi-chunk composition",
      bounded_model_scope:
        "run/table/chunk/sample 数と assignment を finite representative に固定。append prefix transition と documented induction を接続に使うが、任意長の machine-checked theorem とはしない",
      proptest_integration_scope:
        "synthetic MP4 を実 parser/decode path に通す deterministic oracle が timing・packet length・PCM ordering・count mismatch 拒否の接続を補完する。形式的 whole-call proof ではない",
      lean_candidate_scope:
        "Lean: 任意長 run/table accumulation と multi-chunk materialization invariant。採否未決定で Required assurance ではない",
      deferred_scope:
        "任意長/full integer table、parser whole-call symbolic proof、任意長 Vec の確保・I/O・診断・公開 API 全体 no-panic・stsd/PCM extraction の直接 whole-call proof は Deferred/設計境界外",
    };
  }
  const roundtripOrCorrupt = /ROUNDTRIP|CORRUPT|PARTIAL|STRUCT|VIDEO|WRITER|FMT/.test(id);
  return {
    kani_exhaustive_scope: roundtripOrCorrupt
      ? "selective local subboundary only; whole-call/end-to-end symbolic proofはDeferred"
      : "scalar/fixed-width/finite compositionの declared local subboundary",
    bounded_model_scope: /SCAN|MOVI|STREAM|PCM-005|TABLE|EXTRACT/.test(id)
      ? "3 entry/chunk/packetやfixed shapeに限る bounded composition。4+・任意長へ拡張しない"
      : "反復を含まない scalar/fixed prefix が中心",
    proptest_integration_scope:
      roundtripOrCorrupt || id.includes("RANGE")
        ? "round-trip/corruption/partial ingest/integration接続の主保証"
        : "local proofと production integration をつなぐ補完保証",
    lean_candidate_scope: /SCAN|TIME|PCM-CONV|RIFF|TABLE/.test(id)
      ? "任意長/任意回数の termination・accumulation・overflow invariant。採否は未決定で Required ではない"
      : "現行は候補なしまたは優先度低",
    deferred_scope:
      "公開 API 全体 no-panic、dynamic arbitrary length、parser integration全体、diagnostics、I/O、allocationの symbolic whole-call proof",
  };
}
const connectionOverride = {
  "AVI-PCM-005": [
    groupMeta["avi-pcm-integration"].connection_conditions,
    groupMeta["avi-pcm-nan"].connection_conditions,
  ].join("。"),
  "WAV-FMT-005": groupMeta["wav-fmt"].connection_conditions,
  "WAV-WRITER-009": groupMeta["wav-writer-structure"].connection_conditions,
  "WAV-RIFF-002":
    "wav_layout が signature 確認後に同じ helper を呼び、error kind/message を変えないこと",
  "WAV-PCM-LAYOUT-006":
    "sample_layout/decode_samples/decode_waveformatex/decoder 経路が同じ scalar validation helper を使い、error kind/message/precedence を変えないこと",
  "WAV-PCM-CONV-007":
    "decode_samples の integer/float arm と、WavWriter::write_samples が使う WavEncoding::encode_sample の integer/float 分岐が、それぞれ同じ production scalar helper を呼ぶこと。decode_samples stream-order proof は同じ production seam を stereo 2 frame の bounded domain で呼び、samples[i] の wire 位置対応・sample_format/codec・mid-frame 拒否を照合する。shape enum proofs は同じ seam を channels{1,2,3,4}×frames{1,2,3,4}・channels×frames≤4 の 7 shape × 全 6 supported layout concrete fmt、および 3ch frames1 奇数 block_align の mid-frame fault の bounded domain で、shape enum wide proofs は同じ seam を channels×frames∈{5,6} の 6 shape × 全 6 supported layout concrete fmt の bounded domain で、shape enum wider proofs は同じ seam を channels×frames∈{7,8} の 6 shape × 全 6 supported layout concrete fmt の bounded domain で、bounded length proof は同じ seam を channels{1,2,3}×6 layout の非整列長 reject の bounded domain で呼び、error variant/reason を照合する（mono Ok-path の symbolic bounded count decode は measured-infeasible で除外）。writer stream-order proof は WavWriter::new/write_samples/finish の合成 seam を stereo 2 frame × 5 encoding の bounded domain で呼び、出力 byte 列の position i が sample i の期待 wire byte・header size field と一致することを照合する。round-trip proof は同じ出力を decode_wav の parser plumbing（wav_layout/parse_fmt/WavDataLayout/body slice/decode_samples/decoded）へ通し、DecodedAudio の metadata と samples[i] の f64 bit pattern が独立 oracle の期待復号値と一致することを照合する。layout/frame alignment、error kind/message、sample format/codec 名、writer output を変えないこと",
  "WAV-ROUNDTRIP-010":
    "WavWriter::write_samples/finish が生成する RIFF/WAVE byte 列を decode_wav が受理し、DecodedAudio の channels/sample_rate/bits_per_sample/sample_format/codec/frames/samples が入力 bit pattern に対する独立 oracle の期待復号値と一致すること。encode 側 stream-order・decode 側 stream-order・scalar helper proof が各 seam を所有し、本 proof は decode_wav の parser plumbing と writer→reader の end-to-end 値合成を所有する。公開無変換転送 API・任意長・任意 channel/frame 数を変えないこと",
  "MP4-TABLE-005":
    "parser が stts/ctts/stsz count 一致と stsc/stsz 写像数を保証し、pts_series と build_chunk_map を production timing/extraction path から呼ぶこと。finite-shape proof は fixed structural representative、mp4_chunk_map_prefix_step_bounded_exact は prefix 保持の 1 transition、parser oracle は実 decode_mp4 の受理/拒否接続観測。任意長合成は documented induction、whole-call symbolic proof は Deferred",
  "MP4-PCM-EXTRACT-007":
    "C1 table→map、C2 description index→filter/copy、C3 bytes/layout→validation、C4 width/layout→scalar、C5 sample index→frame/channel、C6 parser→first PCM selection。C1 table/caller-loop と C2 の独立モデルの帰納義務、C5 の整数算術モデルは Pass。decode_pcm_bytes の stream-order proof は stereo 2 frame の bounded domain を、shape enum proof は channels{1,2,3,4}×frames{1,2,3,4}・channels×frames≤4 の 7 shape × 6 width（integer 8/16/24/32・float 32/64）concrete layout の bounded domain を、shape enum wide proof は channels×frames∈{5,6} の 6 shape × 6 width の bounded domain を、error proof は channels{0,1,2,3} × frames≤4 の bounded data_len sweep の validation→MediaError 写像（static reason text・accept 境界・SampleFormat label）を所有する。C1/C2/C5 の production 対応は Required/NotRun",
  "AVI-TIME-004":
    "packet_ticks が avi_stream_clock_initial/step の production seam を使い、scalar error を既存 malformed reason へ写像すること。1 packet state composition、unsampled 2 packet 逐次適用の bounded accumulation、sampled post-remainder の dwSampleSize 未満正規化は Pass、sampled 2 packet 合成・任意長 accumulation/stream separation/parser integration の接続は未証明",
};
const unprovenOverride = {
  "WAV-FMT-005": groupMeta["wav-fmt"].unproven_scope,
  "WAV-WRITER-009": groupMeta["wav-writer-structure"].unproven_scope,
  "WAV-PCM-CONV-007": closeoutUnproven(assuranceBoundaryCloseout["WAV-PCM-CONV-007"]),
  "WAV-ROUNDTRIP-010": closeoutUnproven(assuranceBoundaryCloseout["WAV-ROUNDTRIP-010"]),
  "WAV-PCM-LAYOUT-006":
    "data length/frame alignment、PCM conversion、Vec decode、chunk scan、parser integration、diagnostics、I/O、allocation、公開 API 全体 no-panic",
  "WAV-RIFF-002":
    "signature/read/seek、chunk scan、fmt/data/PCM、diagnostics、I/O、allocation、公開 API 全体 no-panic、実ファイル streaming reader 全経路",
  "MP4-TABLE-005": [
    "任意長/full integer stts/ctts time accumulation",
    "任意長/full integer multi-chunk end-to-end materialization",
    "stsc first/spc の全 integer combination",
    "spc 5+",
    "sizes len 5+",
    "5 件以上 sample/chunk/run-table entry",
    "full integer table",
    "parser integration whole-call symbolic proof",
    "PCM extraction/conversion",
    "diagnostics",
    "I/O",
    "allocation",
    "公開 API 全体 no-panic",
  ],
  "MP4-PCM-DECL-006": [
    "parser integration",
    "sample table",
    "PCM extraction/conversion",
    "payload semantics",
    "diagnostics",
    "I/O",
    "allocation",
    "公開 API 全体 no-panic",
  ],
  "MP4-PCM-EXTRACT-007": [
    "4+ entries",
    "任意長/大容量 stream",
    "multi-chunk end-to-end materialization",
    "C4 f32 → f64 の NaN sign/payload/quiet bit の変化は Accepted residual。NaN 分類は Required",
    "C5 float stream の alphabet 外の位置別の変換・分類保証",
    "channels×frames≤6 の bounded shape enum は Kani Pass（stereo 2 frame は mp4-pcm-decode、product≤4 の残り 7 shape は mp4-pcm-decode-shape-enum、product 5..=6 の 6 shape は mp4-pcm-decode-shape-enum-wide が所有）。channels×frames>6 の shape（channels≥7・frames≥7・product>6 内部形状を含む）の Kani bounded exhaustive proof は未証明（parser oracle で補完）",
    "decode_pcm_bytes の error/accept 境界は channels{0,1,2,3}・frames≤4・data_len≤96 byte の bounded sweep で Kani Pass（mp4-pcm-decode-error が MidSample/MidFrame static reason text・accept の samples.len()/SampleFormat label を所有）。channels≥4・5 frame 以上・任意長 stream・UnsupportedWidth の format! reason text は未証明",
    "parser integration whole-call symbolic proof",
    "len65 以降の sample-description scan",
    "track-inclusion predicate の prefix 長 5 以降の scan",
    "compressed codec semantics",
    "diagnostics",
    "I/O",
    "allocation",
    "公開 API 全体 no-panic",
  ],
  "AVI-STREAM-002": [
    "完全な declaration correspondence",
    "任意長 nested walker",
    "複数 strl",
    "longer stream table/dynamic Vec",
    "packet body boundary",
    "timing/PCM/video decode integration",
    "diagnostics",
    "I/O",
    "allocation",
    "公開 API 全体 no-panic",
  ],
  "AVI-MOVI-003": [
    "body boundary/lifetime composition",
    "4件以上の entry",
    "実 Vec accumulation",
    "無制限 iteration",
    "nested movi/list walker 全体",
    "tagとbodyの完全合成",
    "timing/PCM/video decode integration",
    "diagnostics",
    "I/O",
    "allocation",
    "公開 API 全体 no-panic",
  ],
  "AVI-TIME-004": [
    "sampled 2 packet 合成（budget 超過実測）",
    "任意長 packet 列の accumulation invariant（unsampled 2 packet bounded composition は Pass）",
    "任意長 packet 列の termination/overflow invariant",
    "stream separation/interleaving",
    "PCM/parser integration",
    "diagnostics",
    "I/O",
    "allocation",
    "公開 API 全体 no-panic",
  ],
  "AVI-PCM-005": [
    "NotRun: 固定 stereo 形状以外の一般化、float conversion 全域、任意 strf と error precedence の全組合せ",
    "Deferred: 任意長 copy、一般の dynamic Vec、walker/parser integration、whole-call symbolic proof",
    "未証明: 診断の全域、I/O、allocation、公開 API 全体 no-panic",
  ],
};
const properties = classification.target_verification_structure.map((p) => ({
  id: p.id,
  family: p.family,
  property: p.property,
  requirement_state: p.requirement_state,
  overall_verdict: verdictOverride[p.id] ?? p.current_verdict,
  required_assurance: requiredAssuranceOverride[p.id] ?? p.required_assurance,
  method: methodOverride[p.id] ?? p.method,
  granularity: p.granularity,
  boundary: p.boundary,
  execution_budget: p.execution_budget,
  implemented_proofs: proofByProperty.get(p.id) ?? [],
  method_allocation: allocationFor(p.id),
  connection_conditions: connectionOverride[p.id] ?? p.connection_conditions,
  unproven_scope: unprovenOverride[p.id] ?? p.unproven_scope,
  assurance_boundary_closeout: assuranceBoundaryCloseout[p.id],
}));

const spikeText =
  fs.readFileSync("crates/al-media/tests/formal_wav.rs", "utf8") +
  "\n" +
  fs.readFileSync("crates/al-media/tests/formal_containers.rs", "utf8");
const spike = [...spikeText.matchAll(/fn\s+(spike_[A-Za-z0-9_]+)\s*\(/g)].map((m) => m[1]).sort();
const proptest = [
  {
    name: "fmt_data_structure_follows_first_duplicate_or_presence",
    property_ids: ["WAV-FMT-005"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_wav.rs",
  },
  {
    name: "decode_wav_never_panics_on_arbitrary_bytes",
    property_ids: ["WAV-CORRUPT-011"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_wav.rs",
  },
  {
    name: "frame_count_and_range_reads_hold_the_contract",
    property_ids: ["WAV-RANGE-008"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_wav.rs",
  },
  {
    name: "writer_output_round_trips_losslessly",
    property_ids: ["WAV-ROUNDTRIP-010"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_wav.rs",
  },
  {
    name: "writer_new_rejects_exactly_the_documented_invalid_params",
    property_ids: ["WAV-WRITER-009"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_wav.rs",
  },
  {
    name: "write_samples_rejects_exactly_unaligned_lengths",
    property_ids: ["WAV-WRITER-009"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_wav.rs",
  },
  {
    name: "mutated_or_truncated_headers_never_panic",
    property_ids: ["WAV-CORRUPT-011"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_wav.rs",
  },
  {
    name: "container_decoders_never_panic_on_arbitrary_bytes",
    property_ids: ["MP4-CORRUPT-010", "AVI-CORRUPT-009"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_containers.rs",
  },
  {
    name: "mp4_writer_output_round_trips_through_decode",
    property_ids: ["MP4-ROUNDTRIP-009"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_containers.rs",
  },
  {
    name: "avi_writer_output_round_trips_through_decode",
    property_ids: ["AVI-ROUNDTRIP-008"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_containers.rs",
  },
  {
    name: "compressed_audio_is_an_observation_not_an_error",
    property_ids: ["MP4-PARTIAL-008"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_containers.rs",
  },
  {
    name: "missing_or_undecodable_auds_is_audio_unavailable",
    property_ids: ["AVI-PARTIAL-007"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_containers.rs",
  },
  {
    name: "detect_format_follows_signature_rules",
    property_ids: ["WAV-SIG-001", "MP4-SIG-001"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_containers.rs",
  },
  {
    name: "mutated_or_truncated_containers_never_panic",
    property_ids: ["MP4-CORRUPT-010", "AVI-CORRUPT-009"],
    verdict: "Property Tested Pass",
    file: "crates/al-media/tests/formal_containers.rs",
  },
];
const deterministic = [
  ...[
    [
      "wav_public_readers_and_writer_preserve_float32_classification",
      ["WAV-PCM-CONV-007", "WAV-ROUNDTRIP-010"],
    ],
    [
      "mp4_public_decoder_preserves_float32_classification_in_both_endiannesses",
      ["MP4-PCM-EXTRACT-007"],
    ],
    ["avi_public_decoder_preserves_float32_classification_across_wb_packets", ["AVI-PCM-005"]],
  ].map(([name, property_ids]) => ({
    name,
    property_ids,
    verdict: "Pass",
    file: "crates/al-media/tests/pcm_nan_classification.rs",
    note: `整数ワイヤ語を使う公開 Float32 数値経路の固定例。証跡は ${nanEvidence}/verification.md`,
  })),
  {
    name: "avi_first_audio_error_precedence_survives_partial_ingest",
    property_ids: ["AVI-PCM-005", "AVI-PARTIAL-007"],
    verdict: "Pass",
    file: "crates/al-media/tests/formal_containers.rs",
    note: "実 AVI walker・partial ingest・エラー分類と文言を確認する deterministic regression",
  },
  ...[
    "fmt_data_order_presence_duplicates_and_precedence",
    "writer_header_backpatch_and_odd_padding_match_wire_oracle",
    "writer_parameter_errors_preserve_kind_message_and_precedence",
  ].map((name, index) => ({
    name,
    property_ids: [index === 0 ? "WAV-FMT-005" : "WAV-WRITER-009"],
    verdict: "Pass",
    file: "crates/al-media/tests/formal_wav.rs",
    note: "WAV production seam と公開 parser/writer をつなぐ deterministic oracle。proptest には数えない",
  })),
  {
    name: "terminal_chunk_boundaries_follow_pad_and_exact_end_contract",
    property_ids: ["WAV-CHUNK-003", "WAV-SCAN-004"],
    verdict: "Pass",
    file: "crates/al-media/tests/formal_wav.rs",
    note: "proptestではない deterministic regression。13件の正規proptest数に含めない",
  },
  {
    name: "finite_multi_run_table_drives_timing_and_pcm_order_through_parser",
    property_ids: ["MP4-TABLE-005"],
    verdict: "Pass",
    file: "crates/al-media/tests/mp4.rs",
    note: "MP4-TABLE-005 parser integration oracle。multi-run stts/ctts/stsc、4 chunk、5 sample、PCM ordering を実 decode_mp4 で観測する deterministic regression",
  },
  {
    name: "ctts_sample_count_mismatch_is_malformed",
    property_ids: ["MP4-TABLE-005"],
    verdict: "Pass",
    file: "crates/al-media/tests/mp4.rs",
    note: "MP4-TABLE-005 parser precondition oracle。ctts/stsz count mismatch を structural error として拒否する",
  },
  {
    name: "stsc_overmapped_sample_count_is_malformed",
    property_ids: ["MP4-TABLE-005"],
    verdict: "Pass",
    file: "crates/al-media/tests/mp4.rs",
    note: "MP4-TABLE-005 parser precondition oracle。stsc が stsz より多く写像する table を structural error として拒否する",
  },
  {
    name: "stsc_undermapped_sample_count_is_malformed",
    property_ids: ["MP4-TABLE-005"],
    verdict: "Pass",
    file: "crates/al-media/tests/mp4.rs",
    note: "MP4-TABLE-005 parser precondition oracle。stsc が stsz より少なく写像する table を structural error として拒否する",
  },
  ...[
    "mixed_description_multi_chunk_table_copies_only_selected_pcm_in_decode_order",
    "three_channel_integer_frames_preserve_generated_order_across_chunks",
    "float32_and_float64_streams_preserve_generated_frame_order",
    "first_pcm_selection_uses_later_description_and_fixes_first_decoded_track",
    "third_pcm_description_is_selected_after_two_compressed_entries",
    "unsupported_first_pcm_description_is_not_replaced_inside_the_track",
    "mid_sample_failure_allows_selection_of_a_later_pcm_track",
    "empty_valid_pcm_stream_fixes_selection_before_later_pcm_tracks",
    "compressed_only_sound_track_is_capability_observation_without_audio",
    "pcm_without_sample_table_is_observation_then_later_track_is_selected",
    "incomplete_sample_table_is_structural_error_not_track_fallback",
  ].map((name) => ({
    name,
    property_ids: ["MP4-PCM-EXTRACT-007"],
    verdict: "Pass",
    file: "crates/al-media/tests/mp4.rs",
    note: "C1/C2/C5/C6 parser integration oracle。proptestではない deterministic regressionで、13件の正規proptest数に含めない",
  })),
];

const matrix = {
  schema: "al274-kani-coverage-matrix/v1",
  generated_at: "2026-12-11",
  baseline_origin_main: baseline,
  issue: "https://github.com/scarecrow173/audio-lens/issues/274",
  purpose:
    "canonical Kani registry、legacy inventory、spike exclusion、proptest laneを Property 起点の assurance/cost matrix へ正規化・同期する。runner semantics変更ではない",
  vocabulary: {
    requirement_states: ["Required", "Deferred", "NotApplicable"],
    verdicts: ["Pass", "Fail", "NotRun", "Unsupported"],
    assurance_kinds: ["Bounded Exhaustive", "Property Tested", "Model", "Theorem Proved", "None"],
    canonical_classifications: [
      "canonical local",
      "legacy inventory",
      "Deferred",
      "retired-candidate",
    ],
    residual_classes: [
      "proven_bounded_local",
      "measured_infeasible",
      "deferred",
      "accepted_residual",
      "product_contract_gap",
      "required_notrun",
    ],
    notes: [
      "requirement stateとverdictは別軸。Property Tested PassとBounded Exhaustive Passを同一視しない",
      "timeout・環境不足・exit 0・CI greenをProof Passとしない",
      "canonical local proofのPassは宣言した input domain/bound/boundary内だけの保証であり、dynamic arbitrary length、parser integration、公開 API 全体 no-panic、diagnostics、I/O、allocationへ拡張しない",
    ],
  },
  counts: {
    canonical_harnesses: rows.length,
    canonical_local: rows.filter((r) => r.canonical_classification === "canonical local").length,
    legacy_inventory: rows.filter((r) => r.canonical_classification === "legacy inventory").length,
    deferred_classification: rows.filter((r) => r.canonical_classification === "Deferred").length,
    retired_candidate_classification: rows.filter(
      (r) => r.canonical_classification === "retired-candidate",
    ).length,
    spike_excluded: spike.length,
    proptest: proptest.length,
    deterministic_regressions: deterministic.length,
    properties: properties.length,
  },
  execution_contract: {
    canonical_registry: "tools/run-formal-kani.mjs HARNESSES。spike_は含めない",
    selection:
      "AL_KANI_HARNESS_GROUPまたはAL_KANI_HARNESSES。unknownはfail-closed not_run。groupとsubsetは排他",
    assurance_pack_shape:
      "Required local proofをgroupで選択再実行し、legacy inventoryはRequired assurance計算から外す。全件laneはlegacy timeoutを含む運用確認であって assurance pack Passの同義語ではない",
    daily_aggregation:
      "Daily Full CIへ集約する設計契約を文書化するだけで、CI/workflowやrunner semanticsはこの sliceで変更しない",
    full_lane_note: `未指定全件実行は${rows.length}件を逐次実行する現行runner semantics。本matrixはそのregistry coverageを照合するが、legacy timeoutを完了コストにしない`,
  },
  properties,
  harnesses: rows,
  spike_excluded: spike.map((name) => ({
    name,
    classification: "spike excluded",
    reason:
      "ablation/solver/no-stub/stub比較の実験資産。canonical coverageやassurance集計へ混ぜない",
  })),
  proptest,
  deterministic_regressions: deterministic,
  group_costs: groupCost,
  pcm_processing_boundaries: {
    decision_path: "evidence/al274-nan-processing-contract/decision.md",
    precision_conversion_nan_representation: "Accepted residual",
    rows: [
      {
        property_ids: ["WAV-PCM-CONV-007"],
        boundary: "transparent same-format transfer",
        scope: "f64 の算術を伴わない scalar wire identity",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: "evidence/al274-wav-nan-bits-proof/verification.md",
      },
      {
        property_ids: [
          "WAV-PCM-CONV-007",
          "WAV-ROUNDTRIP-010",
          "MP4-PCM-EXTRACT-007",
          "AVI-PCM-005",
        ],
        boundary: "transparent same-format transfer",
        scope:
          "公開無変換転送 API は現行の 3 形式にない product-contract gap。将来の設計と全ビット・frame/channel 順の接続検証",
        requirement_state: "Required",
        verdict: "NotRun",
        evidence_path: `${nanEvidence}/verification.md`,
      },
      {
        property_ids: ["WAV-PCM-CONV-007"],
        boundary: "precision conversion",
        scope: "f32↔f64 の既存 decode / encode scalar。NaN 分類と非 NaN 精度",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: "evidence/al274-wav-nan-bits-proof/verification.md",
      },
      {
        property_ids: ["WAV-PCM-CONV-007", "WAV-ROUNDTRIP-010"],
        boundary: "precision conversion",
        scope: "公開 reader/range reader と writer の固定 stereo Float32 接続・数値 round-trip",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: `${nanEvidence}/verification.md`,
      },
      {
        property_ids: ["MP4-PCM-EXTRACT-007"],
        boundary: "transparent same-format transfer",
        scope: "C2 の bounded sample byte copy と C4 の f64 scalar wire identity",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: "evidence/al274-mp4-pcm-connection-proof/boundary-analysis.md",
      },
      {
        property_ids: ["MP4-PCM-EXTRACT-007"],
        boundary: "transparent same-format transfer",
        scope: "C1/C2 の任意長 production 接続。C5 production refinement を含む Property 全体",
        requirement_state: "Required",
        verdict: "NotRun",
        evidence_path: "evidence/al274-assurance-boundary-decision/decision.md",
      },
      {
        property_ids: ["MP4-PCM-EXTRACT-007"],
        boundary: "precision conversion",
        scope:
          "C4 f32 → f64 scalar と C4/C5 の fixed stereo/two-frame f32 ordering。NaN 分類と非 NaN 精度",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: "evidence/al274-mp4-pcm-float-order-proof/verification.md",
      },
      {
        property_ids: ["MP4-PCM-EXTRACT-007"],
        boundary: "precision conversion",
        scope: "公開 decode_mp4 の stereo Float32 接続。両 endian、10 chunk",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: `${nanEvidence}/verification.md`,
      },
      {
        property_ids: ["AVI-PCM-005"],
        boundary: "transparent same-format transfer",
        scope: "先頭音声の bounded wb 連結。3 packet、各 payload 0..2 byte",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: "evidence/al274-avi-wb-concatenation-proof/boundary-analysis.md",
      },
      {
        property_ids: ["AVI-PCM-005"],
        boundary: "precision conversion",
        scope: "mono 1 sample の WAVEFORMATEX 接続。float は +0、−0、+1.5、−2.5 のみ",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: "evidence/al274-avi-pcm-conversion-proof/verification.md",
      },
      {
        property_ids: ["AVI-PCM-005"],
        boundary: "precision conversion",
        scope:
          "固定 stereo Float32 接続。公開 decode_avi の 2 wb / 10 frame と局所 Kani の 2 wb / 2 frame",
        requirement_state: "Required",
        verdict: "Pass",
        evidence_path: `${nanEvidence}/verification.md`,
      },
      {
        property_ids: ["AVI-PCM-005"],
        boundary: "precision conversion",
        scope: "float conversion 全域と任意 channel/frame への一般化",
        requirement_state: "Required",
        verdict: "NotRun",
        evidence_path: "evidence/al274-avi-pcm-conversion-proof/boundary-analysis.md",
      },
      {
        property_ids: [],
        boundary: "DSP/analysis/playback",
        scope: "非有限値処理の製品別事後条件の定義と検証。PCM Property の scope 外",
        requirement_state: "Required",
        verdict: "NotRun",
        evidence_path: "evidence/al274-nan-processing-contract/decision.md",
      },
    ],
  },
  boundary_designs: {
    "WAV-PCM-CONV-007": {
      requirement_state: "Required",
      verdict: "NotRun",
      evidence_path: "evidence/al274-wav-nan-bits-proof/verification.md",
      witness_path: "evidence/al274-wav-nan-bits-proof/native-negative-witness.json",
      raw_path: "evidence/al274-wav-nan-bits-proof/native-negative-witness.txt",
      historical_bit_identity_verdict: "Fail",
      observed_bits: ["0x7f800001", "0x7ff8000020000000", "0x7fc00001"],
      precision_conversion_judgment: "許容。拡張・縮小の両段階で NaN を維持",
      transparent_transfer_judgment: "同じ変化が無変換転送で起きれば不具合",
      connection:
        "production decode_wav/read_wav_range -> decode_samples -> decode_wav_pcm_f32_sample; WavWriter::write_samples -> WavEncoding::encode_sample -> encode_pcm_f32",
      domain:
        "mono, 48000 Hz, one Float32 sample, fixed 44-byte header plus 4-byte payload; six explicit NaN bit patterns, not exhaustive",
      kani_probe:
        "Kani 0.68.0 / CBMC 6.11.0 maps both 0x7f800001 and 0x7fc00001 to f64 0x7ff0000000000001 and back to f32 0x7f800001; equality succeeds only for the former in this pair. Excluded from native NaN bit-preservation assurance, canonical registry and cost pack",
      kani_diagnosis_path: "evidence/al274-native-kani-float-semantics/verification.md",
      remaining:
        "公開数値経路の固定 Float32 NaN 入力は Example Tested Pass。無変換転送は product-contract gap を伴う Required/NotRun。mono symbolic count・symbolic bounded len・symbolic fmt・unsupported fmt integration・f64 stereo 2 frame round-trip は measured-infeasible。任意長/dynamic Vec/parser whole-call/diagnostics/I/O/allocation は Deferred",
      overall_verdict_note:
        "旧 bit 同一性 assertion は Fail。WAV-PCM-CONV-007 と WAV-ROUNDTRIP-010 は処理境界を適用し Required/NotRun。既存 scalar proof と非 NaN proptest の Pass は宣言範囲のみ",
    },
    "MP4-TABLE-005": {
      evidence_path: "evidence/al274-mp4-table-residual-proof/boundary-analysis.md",
      verification_path: "evidence/al274-mp4-table-overall/verification.md",
      overall_evidence_path: "evidence/al274-mp4-table-overall/boundary-analysis.md",
      rerun_groups: ["mp4-table-chunk-map", "mp4-table-time", "mp4-table-finite-shape"],
      required_member_set: {
        kani_proofs: [
          "mp4-table-chunk-map group 14 proof",
          "mp4-table-time group 3 proof",
          "mp4-table-finite-shape group 6 proof（current fresh Pass。historical pre-refactor Pass は別証拠として分離）",
          "mp4_chunk_map_prefix_step_bounded_exact",
        ],
        deterministic_parser_oracle: [
          "finite_multi_run_table_drives_timing_and_pcm_order_through_parser",
          "ctts_sample_count_mismatch_is_malformed",
          "stsc_overmapped_sample_count_is_malformed",
          "stsc_undermapped_sample_count_is_malformed",
        ],
        mutation_evidence: [
          "evidence/al274-mp4-table-chunk-map-proof/mutation/",
          "evidence/al274-mp4-table-residual-proof/mutation-dts-wrapping/",
          "evidence/al274-mp4-table-residual-proof/mutation-append-wrapping/",
          "evidence/al274-mp4-table-overall/mutation-parser-preconditions/",
        ],
        cost_evidence:
          "evidence/al274-cost-matrix-completion/cost-measurement.json の controlled assurance-pack lane。MP4-TABLE-005 aggregate は prefix step を shared proof として重複計上せず property view にだけ追加する",
      },
      connection_assembly: [
        {
          id: "T1 stts/ctts run table → DTS/CTS/PTS",
          precondition:
            "parser が stts/ctts declared count を file length で制限し、展開後の stsz count と一致させる",
          postcondition:
            "decode-order DTS、composition offset、checked PTS が malformed overflow を拒否しつつ timing observation へ渡る",
          evidence:
            "mp4-table-time 3 proof Pass + finite multi-run parser oracle + ctts mismatch oracle",
          residual: "任意長/full integer run table の machine-checked invariant は Deferred",
        },
        {
          id: "T2 stsc/stsz/stco → chunk map",
          precondition:
            "stsc entry が ascending/covering、stsz count と map 数が一致し、offset addition が u64 に収まる",
          postcondition:
            "sample decode order の (file offset,size,sd) map が prefix を保って構築され、count mismatch/overflow では malformed を返す",
          evidence:
            "mp4-table-chunk-map 14 proof + mp4_chunk_map_prefix_step_bounded_exact Pass + stsc over/undermapping parser oracle。mp4-table-finite-shape 6 proof は proof-cost decomposition 後の current fresh verdict で Pass",
          residual:
            "stsc first/spc 全 integer combination、spc/sizes len 5+、任意長/full integer table は Deferred。任意長合成は documented induction であり machine-checked theorem ではない",
        },
        {
          id: "T3 sample table → parser/decode integration",
          precondition:
            "synthetic writer が規格上 valid な multi-run stts/ctts/stsc、4 chunk、5 sample、variable size を生成する",
          postcondition:
            "実 decode_mp4 が DTS/PTS、packet lengths、PCM byte ordering を観測し、構造不正を integrity observation へ落とさず malformed で拒否する",
          evidence:
            "finite_multi_run_table_drives_timing_and_pcm_order_through_parser Pass + 3 件の malformed precondition oracle Pass",
          residual:
            "parser whole-call symbolic proof、全 codec、diagnostics、I/O、allocation、公開 API 全体 no-panic は Deferred/設計境界外",
        },
      ],
      overall_verdict_note:
        "MP4-TABLE-005 の finite-shape local proof は proof-cost decomposition 後の current fresh lane で 6/6 Pass（end-to-end 160.363 s / 3511388 KiB、group 247.893 s / 3511388 KiB）。historical pre-refactor Pass/cost（end-to-end 35.127 s / 3610864 KiB、group 67.644 s / 3610864 KiB）は比較証拠として残すが current assurance の根拠ではない。timeout/inconclusive を coverage に数えず、任意長/full integer table や parser whole-call symbolic proof は引き続き Deferred/未証明領域として残る。Property overall Pass は bounded model + deterministic parser oracle + documented induction の宣言範囲に限る",
    },
    "MP4-PCM-EXTRACT-007": {
      evidence_path: "evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md",
      float_ordering: {
        evidence_path: `${floatOrderEvidence}boundary-analysis.md`,
        rerun_group: "mp4-pcm-decode",
      },
      decode_shape_enum: {
        evidence_path: "evidence/al274-mp4-pcm-decode-shape-enum-proof/boundary-analysis.md",
        verification_path: "evidence/al274-mp4-pcm-decode-shape-enum-proof/verification.md",
        rerun_group: "mp4-pcm-decode-shape-enum",
      },
      decode_shape_enum_wide: {
        evidence_path: "evidence/al274-mp4-pcm-decode-shape-enum-wide/boundary-analysis.md",
        verification_path: "evidence/al274-mp4-pcm-decode-shape-enum-wide/verification.md",
        rerun_group: "mp4-pcm-decode-shape-enum-wide",
      },
      decode_error: {
        evidence_path: "evidence/al274-mp4-pcm-decode-error-wide/boundary-analysis.md",
        verification_path: "evidence/al274-mp4-pcm-decode-error-wide/verification.md",
        rerun_group: "mp4-pcm-decode-error",
      },
      first_selection: {
        evidence_path: "evidence/al274-mp4-pcm-first-selection-proof/boundary-analysis.md",
        rerun_group: "mp4-pcm-first-selection",
      },
      connection_closure: {
        evidence_path: "evidence/al274-mp4-pcm-connection-proof/boundary-analysis.md",
        verification_path: "evidence/al274-mp4-pcm-connection-proof/verification.md",
        rerun_group: "mp4-pcm-connection",
      },
      arbitrary_length_theorem: {
        evidence_path: `${mp4TheoremEvidence}/boundary-analysis.md`,
        verification_path: `${mp4TheoremEvidence}/verification.md`,
        subboundaries: [
          {
            id: "C5 index ↔ frame/channel and wire window",
            target: "独立整数モデル",
            domain:
              "N≤u64::MAX、幅 1/2/3/4/8、channel 1..=65535、完全 frame。任意の有効 index と座標",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Theorem Proved",
            artifact_path: `${mp4TheoremEvidence}/c5-index.smt2`,
            result_path: `${mp4TheoremEvidence}/c5-post-revert.txt`,
          },
          {
            id: "C2 selected entry concatenation model",
            target: "独立 QF_UFLIA モデルの base と任意の 1 step の帰納義務",
            domain:
              "u64 offset/入力長、u32 size/description、任意有限 entry 数、位置関数の全 byte 値。数学的累積長、容量上限は条件付き",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Model",
            invariant:
              "skip/選択 append で cursor 進行、順序・累積長・既出 byte 保存。選択 overflow は終端超過より先。最初の error で prefix を保って停止",
            residual:
              "帰納の合成は文書。Rust caller/range/Vec の refinement、4+ entries・全 byte 値の Kani exhaustive、allocation、parser whole-call はモデル外",
            sync_commit: "f28e261c3115eb0c57b6f207af85f62cf57a212e",
            artifact_path: `${mp4CopyModelEvidence}/c2-selected-copy.smt2`,
            artifact_sha256: "2255e7729c4a0914610dc82197f5d6b50ffadcf59ed8545a1a244360b66a2914",
            evidence_path: `${mp4CopyModelEvidence}/boundary-analysis.md`,
            verification_path: `${mp4CopyModelEvidence}/verification.md`,
            result_path: `${mp4CopyModelEvidence}/c2-post-revert.txt`,
            cost: { elapsed_s: 0.02, max_rss_kib: 34048 },
          },
          {
            id: "C1 table → map induction model",
            target: "独立 QF_UFLIA モデルの stsc run/append step と table exhaustion の帰納義務",
            domain:
              "任意有限 run/chunk/sample、sentinel chunks+1 が u32 に収まる成功領域、u64 chunk base/offset、u32 size/spc/sd、任意の既処理 prefix。数学的 cursor/consumed",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Model",
            invariant:
              "stsc append は frontier を進め assignment prefix を保存。sample append は cursor/map_len を進め tuple offset=base+consumed・prefix 保存・最終 sample の overflow 拒否。全 chunk 成功後は exact exhaustion",
            residual:
              "帰納の合成は文書。Rust caller/Vec/usize-u32 conversion の refinement、invalid run の任意長 exact complement、最初の error 停止、allocation、parser whole-call はモデル外",
            sync_commit: "0d17586af8a05f9ae01471ae83dfff11b7e071a0",
            artifact_path: `${mp4TableMapModelEvidence}/c1-table-map.smt2`,
            artifact_sha256: "0ae3953d47f65b9df7473efb8377a80f3687e7bd385fbc93af2764b3fa83e0e3",
            evidence_path: `${mp4TableMapModelEvidence}/boundary-analysis.md`,
            verification_path: `${mp4TableMapModelEvidence}/verification.md`,
            result_path: `${mp4TableMapModelEvidence}/c1-post-revert.txt`,
            cost: { elapsed_s: 0.02, max_rss_kib: 33536 },
          },
          {
            id: "C1 spc=1 caller-loop result induction model",
            target:
              "独立 cvc5 structural-induction モデルの zipped unit-chunk caller input、missing size、overflow、trailing exactness、result collapse、ordered concatenation/index correspondence の帰納義務",
            domain:
              "任意有限 unit chunk list、各 chunk の u64 base、現在 idx に対応する u32 size または exhaustion、nonzero u32 sd、追加の trailing size count。成功は no-overflow/no-missing/no-trailing の exact complement。Rust Vec/usize/allocation はモデル外",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Model",
            invariant:
              "caller loop result は accepted exact complement に一致し、成功時の tuple 数は chunk 数、順序連結と index 対応を保つ。missing size/end overflow/trailing sizes は受理しない",
            residual:
              "production build_chunk_map の outer loop/Vec growth/idx mutation への direct refinement、spc!=1、stsc expansion、cross-language oracle equivalence、allocation、parser whole-call は未接続",
            sync_commit: "bc64b8af18e6cabac764c760ae0595511c2e6aaf",
            artifact_path: `${mp4CallerLoopModelEvidence}/c1-caller-loop-induction.smt2`,
            artifact_sha256: "3db135b389e7ee56b1e06c6e4546eab709b814dad19dd8c52950ae681ccd2af6",
            evidence_path: `${mp4CallerLoopModelEvidence}/boundary-analysis.md`,
            verification_path: `${mp4CallerLoopModelEvidence}/verification.md`,
            result_path: `${mp4CallerLoopModelEvidence}/model-canonical-post-revert/output.txt`,
            cost: { elapsed_s: 0.12, max_rss_kib: 25856 },
          },
          {
            id: "C1 spc=1 production caller adapter refinement",
            target:
              "production append_chunk_map_entry/finish_chunk_map の 1 append transition、direct first-error Result、terminal finish",
            domain:
              "step は任意長/任意内容 prefix、idx<=sizes.len、任意長/任意 u32 sizes、full u64 base/full u32 sd の spc=1。terminal は overflow partial append/accepted/trailing/empty の representative finite scalar witness。Rust Vec object layout は 2^40 以下",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Bounded Exhaustive",
            invariant:
              "accepted advance は size presence/no-overflow exact complementで idx+1・tuple append・prefix保存。error は direct Result で caller を short-circuit し、finish は trailing exactnessと first error/empty/accepted result shapeを保つ",
            residual:
              "outer loop の arbitrary-length composition、spc!=1/stsc expansion、allocation/reallocation 自体、direct loop frame contract、cross-language memory-model equivalence、parser whole-call は未接続",
            sync_commit: "216679ea8313b2cb40cb5621616dc47b14442f96",
            artifact_path: "crates/al-media/src/mp4.rs",
            evidence_path: "evidence/al274-mp4-finite-shape-cost/decomposition-design.md",
            verification_path: "evidence/al274-mp4-finite-shape-cost/verification.md",
            result_path:
              "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-caller-adapter/verdict.json",
            cost: { elapsed_s: 83.282, max_rss_kib: 4217712 },
          },
          {
            id: "C1-PC-OL1a production outer-loop representative index seam",
            target:
              "production build_chunk_map outer-loop body seam append_chunk_map_entry の 1 iteration/index refinement",
            domain:
              "already-expanded per_chunk 長4・spc=1・非零代表 index 2。sd は full u32、target offset は overflow sticky witness。初期 state は empty samples/idx。Vec/arbitrary prefix との合成は除外",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Bounded Exhaustive",
            invariant:
              "seam は同じ chunk_i で per_chunk entry と chunk_offsets entryを読み、append transitionをちょうど1回適用する。overflow は direct first-error Result、accepted/trailing/empty finish shapeを保つ",
            residual:
              "symbolic index quantification、arbitrary prefix との合成、outer-loop arbitrary composition/induction、複数 iteration、Vec frame/allocation、spc!=1、stsc expansion、sentinel conversion、cross-language equivalence、parser whole-call は未接続",
            sync_commit: "216679ea8313b2cb40cb5621616dc47b14442f96",
            artifact_path: "crates/al-media/src/mp4.rs",
            evidence_path: "evidence/al274-mp4-finite-shape-cost/decomposition-design.md",
            verification_path: "evidence/al274-mp4-finite-shape-cost/verification.md",
            result_path:
              "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-caller-adapter/verdict.json",
            cost: { elapsed_s: 30.937, max_rss_kib: 799296 },
          },
          {
            id: "C1-PC-OL1b production outer-loop symbolic index seam",
            target:
              "production build_chunk_map outer-loop body seam append_chunk_map_entry の symbolic index quantification",
            domain:
              "already-expanded per_chunk 長1..=4・全 entry spc=1 の finite shapeを exhaustive case splitし、各 shapeで symbolic chunk_i（0 <= chunk_i < len）。sd は full u32、sample size は u8-derived positive scalar、offset/sd decoy は distinct scalar。初期 state は empty samples/idx。arbitrary prefix allocation との合成は除外",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Bounded Exhaustive",
            invariant:
              "seam は全ての finite len/index で同じ chunk_i の per_chunk entry と chunk_offsets entryを読み、append transitionをちょうど1回適用する。accepted finish は expected tuple exactnessを保ち、wrong-entry use、indexずれ、double appendを distinct scalarで検査する",
            residual:
              "arbitrary prefix allocation との合成、outer-loop arbitrary composition/induction、複数 iteration、Vec frame/allocation、spc!=1、stsc expansion、sentinel conversion、cross-language equivalence、parser whole-call は未接続",
            sync_commit: "216679ea8313b2cb40cb5621616dc47b14442f96",
            artifact_path: "crates/al-media/src/mp4.rs",
            evidence_path: "evidence/al274-mp4-finite-shape-cost/decomposition-design.md",
            verification_path: "evidence/al274-mp4-finite-shape-cost/verification.md",
            result_path:
              "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-caller-adapter/verdict.json",
            cost: { elapsed_s: 30.937, max_rss_kib: 799296 },
          },
          {
            id: "C1-PC-SPC2-OL1 spc=2 outer-loop seam composition",
            target: "spc=2 intra-chunk transition composed with OL1b finite outer-loop index seam",
            domain:
              "already-expanded per_chunk len4 fixed、positions 0..3 exhaustive finite case split、target entry spc=2、decoy entries spc=1 distinct sd/offset、sizes len2 exact/full u32、target base full u64、empty initial samples/idx。arbitrary prefix allocation との合成は除外",
            requirement_state: "Required",
            verdict: "Pass",
            assurance_kind: "Bounded Exhaustive",
            invariant:
              "seam は同じ chunk_i の entry/offsetを使い、accepted では target sd の 2 tuple を ordered concatenationで追加し、2件目 offset=base+sizes[0]、idx exact consumptionを保つ。first/second end overflow は rejected exact complementで、direct first-error Result を返す",
            residual:
              "arbitrary prefix allocation との合成、outer-loop arbitrary composition/induction、複数 iteration、Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、sentinel conversion、cross-language equivalence、parser whole-call は未接続",
            sync_commit: "216679ea8313b2cb40cb5621616dc47b14442f96",
            artifact_path: "crates/al-media/src/mp4.rs",
            evidence_path: "evidence/al274-mp4-finite-shape-cost/decomposition-design.md",
            verification_path: "evidence/al274-mp4-finite-shape-cost/verification.md",
            result_path:
              "evidence/al274-mp4-finite-shape-cost/regressions/mp4-c1-spc2-outer-seam/verdict.json",
            cost: { elapsed_s: 42.017, max_rss_kib: 394084 },
          },
          {
            id: "C1 table → map production connection",
            target:
              "Rust chunk_samples/build_chunk_map/append_chunk_samples の任意長接続、Vec・usize/u32 変換、最初の error 停止",
            requirement_state: "Required",
            verdict: "NotRun",
          },
          {
            id: "C2 selected entry concatenation",
            target: "Rust caller/range/Vec の任意長接続と固定幅累積長の事前条件充足",
            requirement_state: "Required",
            verdict: "NotRun",
          },
          {
            id: "C5 production refinement",
            target: "Rust caller/固定幅算術との対応、scalar dispatch、Vec 出力 prefix の任意長合成",
            requirement_state: "Required",
            verdict: "NotRun",
          },
        ],
      },
      connection_assembly: [
        {
          id: "C1 sample table → chunk map",
          precondition:
            "parser が stts/stsz count 一致と table validation を通し、build_chunk_map が idx=0・空 prefix から同じ append transition を適用する",
          postcondition:
            "各 chunk の ordered suffix を prefix 保持で追加し、count mismatch/overflow では map を返さない",
          evidence:
            "mp4-table-finite-shape（proof-cost decomposition 後の current fresh lane で 6/6 Pass） + mp4_chunk_map_prefix_step_bounded_exact Pass + mp4-c1-arbitrary-caller Pass + mp4-c1-caller-adapter Pass + mp4-c1-spc2-outer-seam Pass + 独立 C1 モデルの帰納義務 Pass + multi-chunk parser oracle",
          residual:
            "adapter step/terminal refinement、C1-PC-OL1a representative outer-loop seam、C1-PC-OL1b finite-shape symbolic index quantification、C1-PC-SPC2-OL1 spc=2 finite seam composition は Pass だが、arbitrary prefix と index pairing の合成、Rust outer loop 任意長接続、usize/u32 sentinel、invalid run exact complement、arbitrary spc/spc>=3/missing-trailing synthesis/stsc expansion、cross-language memory-model equivalenceは NotRun。spc/sizes len 5+ と whole parser symbolic proofは未証明",
        },
        {
          id: "C2 chunk map → sample extraction/copy",
          precondition: "C1 の map と C6 の selected 1-based sample-description index",
          postcondition:
            "選択 entry だけを decode order で連結し、選択外 invalid を読まず、選択内最初の invalid で prefix 非破壊のまま失敗する",
          evidence:
            "mp4_sample_byte_range_exact + stream-copy 3-entry proofs + mp4_extract_sample_bytes_prefix_step_bounded_exact Pass + 独立 C2 モデルの帰納義務 Pass + mixed-description parser oracle",
          residual:
            "Rust 任意長接続と Vec capacity の事前条件は NotRun。4+ entries/任意 byte alphabet/大容量 stream の Kani exhaustive proof は未証明",
        },
        {
          id: "C3 copied bytes → decode validation",
          precondition: "C2 が連結した byte 長と選択 entry の layout",
          postcondition:
            "unsupported width → mid-sample → mid-frame の優先順で受理/拒否し、受理時に正の width を返す",
          evidence: "mp4_decode_pcm_validation_bounded_exact Pass",
          residual: "構造を代表する 8 length shape。任意 len usize の全列ではない",
        },
        {
          id: "C4 validation → integer/float scalar",
          precondition: "C3 が返す width と宣言された signed/endian/bits",
          postcondition:
            "正しい scalar helperへ dispatchし、符号・unsigned offset・endian・型ラベルを保つ",
          evidence:
            "mp4-pcm-extraction width別 integer proofs + mp4-pcm-float-conversion proofs + fixed stream ordering proofs",
          residual:
            "f32 → f64 の NaN sign/payload/quiet bit の変化は Accepted residual。NaN → NaN は Required",
        },
        {
          id: "C5 scalar → frame alignment/interleaving",
          precondition:
            "C3/C4 の width と scalar conversion。sample_index = frame * channels + channel",
          postcondition:
            "output index sample_index が wire window sample_index * width の scalar に対応し、prefix が保持される",
          evidence:
            "mp4_decode_pcm_integer/float prefix step proofs Pass + mp4_decode_pcm_*_shape_{le3,eq4}_width*_bounded_exact Pass（decode_pcm_bytes の channels×frames≤4 bounded shape enum）+ mp4_decode_pcm_*_shape_wide_width*_bounded_exact Pass（decode_pcm_bytes の channels×frames∈{5,6} bounded shape enum wide）+ 独立 C5 整数算術モデル Pass + 3ch/float generated parser oracle",
          residual:
            "Rust caller と decode/push の任意長 prefix 合成は NotRun。Kani の byte alphabet は有限。channels×frames>6 の shape は未証明",
        },
        {
          id: "C6 declaration/parser → first PCM selection",
          precondition: "抽出有効な soun track と declaration order",
          postcondition:
            "最初の PCM-decodable entryの1-based index/layoutをC1–C5へ渡し、最初のOkで選択を固定する",
          evidence:
            "mp4_first_pcm_selection_len2/len3_bounded_exact Pass + mp4_first_pcm_selection_bounded_len_exact Pass（prefix 長 0..=4）+ mp4_first_pcm_selection_bounded_len6_exact Pass（prefix 長 0..=6）+ mp4_first_pcm_selection_bounded_len8_exact Pass（prefix 長 0..=8）+ mp4_first_pcm_selection_bounded_len12_tail_exact Pass（positions 8..=11 の tail window。bounded-length-8 proof との union で prefix 長 0..=12）+ mp4_first_pcm_selection_bounded_len16_tail_exact Pass（positions 12..=15 の tail window。len8/len12-tail proof との union で prefix 長 0..=16）+ mp4_first_pcm_selection_bounded_len18_tail_exact Pass（positions 16..=17 の tail window。len8/len12-tail/len16-tail proof との union で prefix 長 0..=18）+ mp4_first_pcm_selection_bounded_len19_tail_exact Pass（position 18 の singleton len 19 tail window）+ mp4_first_pcm_selection_bounded_len20_tail_exact Pass（position 19 の singleton len 20 tail window）+ mp4_first_pcm_selection_bounded_len21_tail_exact Pass（position 20 の singleton len 21 tail window）+ mp4_first_pcm_selection_bounded_len22_tail_exact Pass（position 21 の singleton len 22 tail window）+ mp4_first_pcm_selection_bounded_len23_tail_exact Pass（position 22 の singleton len 23 tail window）+ mp4_first_pcm_selection_bounded_len24_tail_exact Pass（position 23 の singleton len 24 tail window）+ mp4_first_pcm_selection_bounded_len25_tail_exact Pass（position 24 の singleton len 25 tail window）+ mp4_first_pcm_selection_bounded_len26_tail_exact Pass（position 25 の singleton len 26 tail window）+ mp4_first_pcm_selection_bounded_len27_tail_exact Pass（position 26 の singleton len 27 tail window）+ mp4_first_pcm_selection_bounded_len28_tail_exact Pass（position 27 の singleton len 28 tail window）+ mp4_first_pcm_selection_bounded_len29_tail_exact Pass（position 28 の singleton len 29 tail window）+ mp4_first_pcm_selection_bounded_len30_tail_exact Pass（position 29 の singleton len 30 tail window）+ mp4_first_pcm_selection_bounded_len31_tail_exact Pass（position 30 の singleton len 31 tail window）+ mp4_first_pcm_selection_bounded_len32_tail_exact Pass（position 31 の singleton len 32 tail window）+ mp4_first_pcm_selection_bounded_len33_tail_exact Pass（position 32 の singleton len 33 tail window） + mp4_first_pcm_selection_bounded_len34_tail_exact Pass（position 33 の singleton len 34 tail window） + mp4_first_pcm_selection_bounded_len35_tail_exact Pass（position 34 の singleton len 35 tail window） + mp4_first_pcm_selection_bounded_len36_tail_exact Pass（position 35 の singleton len 36 tail window） + mp4_first_pcm_selection_bounded_len37_tail_exact Pass（position 36 の singleton len 37 tail window） + mp4_first_pcm_selection_bounded_len38_tail_exact Pass（position 37 の singleton len 38 tail window） + mp4_first_pcm_selection_bounded_len39_tail_exact Pass（position 38 の singleton len 39 tail window） + mp4_first_pcm_selection_bounded_len40_tail_exact Pass（position 39 の singleton len 40 tail window） + mp4_first_pcm_selection_bounded_len41_tail_exact Pass（position 40 の singleton len 41 tail window） + mp4_first_pcm_selection_bounded_len42_tail_exact Pass（position 41 の singleton len 42 tail window） + mp4_first_pcm_selection_bounded_len43_tail_exact Pass（position 42 の singleton len 43 tail window） + mp4_first_pcm_selection_bounded_len44_tail_exact Pass（position 43 の singleton len 44 tail window） + mp4_first_pcm_selection_bounded_len45_tail_exact Pass（position 44 の singleton len 45 tail window） + mp4_first_pcm_selection_bounded_len46_tail_exact Pass（position 45 の singleton len 46 tail window） + mp4_first_pcm_selection_bounded_len47_tail_exact Pass（position 46 の singleton len 47 tail window） + mp4_first_pcm_selection_bounded_len48_tail_exact Pass（position 47 の singleton len 48 tail window） + mp4_first_pcm_selection_bounded_len49_tail_exact Pass（position 48 の singleton len 49 tail window） + mp4_first_pcm_selection_bounded_len50_tail_exact Pass（position 49 の singleton len 50 tail window） + mp4_first_pcm_selection_bounded_len51_tail_exact Pass（position 50 の singleton len 51 tail window） + mp4_first_pcm_selection_bounded_len52_tail_exact Pass（position 51 の singleton len 52 tail window） + mp4_first_pcm_selection_bounded_len53_tail_exact Pass（position 52 の singleton len 53 tail window） + mp4_first_pcm_selection_bounded_len54_tail_exact Pass（position 53 の singleton len 54 tail window） + mp4_first_pcm_selection_bounded_len55_tail_exact Pass（position 54 の singleton len 55 tail window） + mp4_first_pcm_selection_bounded_len56_tail_exact Pass（position 55 の singleton len 56 tail window） + mp4_first_pcm_selection_bounded_len57_tail_exact Pass（position 56 の singleton len 57 tail window） + mp4_first_pcm_selection_bounded_len58_tail_exact Pass（position 57 の singleton len 58 tail window） + mp4_first_pcm_selection_bounded_len59_tail_exact Pass（position 58 の singleton len 59 tail window） + mp4_first_pcm_selection_bounded_len60_tail_exact Pass（position 59 の singleton len 60 tail window） + mp4_first_pcm_selection_bounded_len61_tail_exact Pass（position 60 の singleton len 61 tail window） + mp4_first_pcm_selection_bounded_len62_tail_exact Pass（position 61 の singleton len 62 tail window） + mp4_first_pcm_selection_bounded_len63_tail_exact Pass（position 62 の singleton len 63 tail window） + mp4_first_pcm_selection_bounded_len64_tail_exact Pass（position 63 の singleton len 64 tail window。union で prefix 長 0..=64） + mp4_pcm_track_inclusion_bounded_exact Pass（pcm_tracks filter per-track predicate、prefix 長 0..=4） + parser integration oracle",
          residual:
            "長さ 65 以降の scan、track-inclusion predicate の prefix 長 5 以降の scan、parser whole-call symbolic proofは未証明",
        },
      ],
      overall_verdict_note:
        "C1 table/caller-loop と C2 の独立モデルの帰納義務、C5 の整数算術モデルは Pass。C1/C2/C5 の production 対応は Required/NotRun。Property overall は NotRun",
    },
  },
  cost_matrix_design: {
    evidence_path: "evidence/al274-kani-coverage-matrix/cost-matrix-design.md",
    comparability: ["comparable", "partial", "not-comparable"],
    property_measurements: priorMatrix?.cost_matrix_design?.property_measurements ?? null,
    assurance_pack_measurements:
      priorMatrix?.cost_matrix_design?.assurance_pack_measurements ?? null,
    missing_reason:
      priorMatrix?.cost_matrix_design?.missing_reason ??
      "Property/pack の完全集計を実測していない。既存 proof/group 記録から補間しない",
  },
  approval_required_decisions: [],
  approval_required_note:
    "既存 Requiredを弱める再分類は適用していない。dynamic/parser integrationをKani local proofの保証範囲から外す記述は、POLICIES §6.2-6.4と既存boundary ruleにある手法適合の明確化であり、Property自体の Required stateは維持する。今後 Bounded Exhaustive Requiredを Property Tested/Deferredへ下げる提案が必要になった場合は、適用せず別途承認対象として記録する",
};

if (priorMatrix?.cost_matrix) {
  matrix.cost_matrix = structuredClone(priorMatrix.cost_matrix);
  for (const id of ["WAV-PCM-CONV-007", "WAV-ROUNDTRIP-010"]) {
    const aggregate = matrix.cost_matrix.property_aggregates?.find((a) => a.unit_id === id);
    if (aggregate) aggregate.property_overall_verdict = verdictOverride[id];
  }
  const currentLocalHarnesses = rows
    .filter((r) => r.canonical_classification === "canonical local")
    .map((r) => r.harness);
  const measuredMembers = new Set(matrix.cost_matrix.assurance_pack?.selected_members ?? []);
  const measurementIsCurrent =
    measuredMembers.size === currentLocalHarnesses.length &&
    currentLocalHarnesses.every((h) => measuredMembers.has(h));
  if (measurementIsCurrent) {
    delete matrix.cost_matrix.current_registry_extension;
  } else {
    const extensionMembers = currentLocalHarnesses.filter((h) => !measuredMembers.has(h));
    const extensionGroups = [
      ...new Set(extensionMembers.map((h) => groupOf.get(h)).filter(Boolean)),
    ];
    matrix.cost_matrix.current_registry_extension = {
      selected_members: extensionMembers,
      current_member_count: currentLocalHarnesses.length,
      controlled_pack_verdict: "NotRun",
      controlled_pack_elapsed_ms: null,
      reason:
        "既存 controlled pack は measurement evidence に記録された当時の member 集合の実測。追加 member は別 selective lane の cost で、現行 controlled pack の wall time は未測定。合算して補間しない",
      selective_group_evidence: extensionGroups.map((group) => verdictPath[group]).filter(Boolean),
      boundary_evidence: "evidence/al274-mp4-pcm-first-selection-bounded-len/boundary-analysis.md",
    };
  }
  const measurementPath = matrix.cost_matrix.measurement_evidence;
  if (measurementPath && fs.existsSync(path.join(repo, measurementPath))) {
    const measurement = JSON.parse(fs.readFileSync(path.join(repo, measurementPath), "utf8"));
    const attempts = new Map((measurement.attempts ?? []).map((a) => [a.member_id, a]));
    const tableAggregate = (matrix.cost_matrix.property_aggregates ?? []).find(
      (a) => a.unit_id === "MP4-TABLE-005",
    );
    const tableProperty = properties.find((p) => p.id === "MP4-TABLE-005");
    if (tableAggregate && tableProperty) {
      const members = [
        ...new Set(
          rows
            .filter(
              (r) =>
                r.canonical_classification === "canonical local" &&
                r.property_ids.includes("MP4-TABLE-005"),
            )
            .map((r) => r.harness),
        ),
      ];
      const memberAttempts = members.map((m) => attempts.get(m)).filter(Boolean);
      const elapsed = memberAttempts.reduce((sum, a) => sum + (a.elapsed_ms ?? 0), 0);
      const rssMeasured = memberAttempts.filter((a) => typeof a.max_rss_kb === "number");
      const breakdown = {};
      for (const a of memberAttempts) breakdown[a.verdict] = (breakdown[a.verdict] ?? 0) + 1;
      tableAggregate.property_overall_verdict = tableProperty.overall_verdict;
      tableAggregate.requirement_state = tableProperty.requirement_state;
      tableAggregate.selected_members = members;
      tableAggregate.selected_member_count = members.length;
      tableAggregate.recorded_attempt_count = memberAttempts.length;
      tableAggregate.missing_members = members.filter((m) => !attempts.has(m));
      tableAggregate.verdict_breakdown = breakdown;
      tableAggregate.observed_attempt_elapsed_ms = memberAttempts.length > 0 ? elapsed : null;
      tableAggregate.completed_proof_cost_ms =
        tableAggregate.missing_members.length === 0 &&
        memberAttempts.length === members.length &&
        memberAttempts.every((a) => a.verdict === "Pass")
          ? elapsed
          : null;
      tableAggregate.max_observed_rss_kb = rssMeasured.length
        ? Math.max(...rssMeasured.map((a) => a.max_rss_kb))
        : null;
      tableAggregate.rss_measured_members = rssMeasured.length;
      tableAggregate.rss_missing_members = members.length - rssMeasured.length;
    }
  }
}

fs.mkdirSync(outDir, { recursive: true });
fs.writeFileSync(path.join(outDir, "coverage-matrix.json"), `${JSON.stringify(matrix, null, 2)}\n`);

function esc(s) {
  return String(s).replaceAll("|", "\\|").replaceAll("\n", "<br>");
}
let md = `# AL#274 Kani coverage/assurance-cost matrix\n\nbaseline \`origin/main\`: \`${baseline}\`。本表は \`coverage-matrix.json\` の人間向け写しであり、schema/語彙の正本は同 JSONと \`README.md\` にある。\n\n`;
md += `## 件数\n\n| 集合 | 件数 |\n| --- | ---: |\n| canonical harness | ${matrix.counts.canonical_harnesses} |\n| canonical local proof | ${matrix.counts.canonical_local} |\n| legacy inventory | ${matrix.counts.legacy_inventory} |\n| spike excluded | ${matrix.counts.spike_excluded} |\n| 正規 proptest | ${matrix.counts.proptest} |\n| deterministic regression | ${matrix.counts.deterministic_regressions} |\n| Property | ${matrix.counts.properties} |\n\n`;
md += `## Property別の分担\n\n| Property | 要求状態 | 現行 verdict | Kani exhaustive/bounded model | proptest/integration | Lean candidate / Deferred | 未証明 scope |\n| --- | --- | --- | --- | --- | --- | --- |\n`;
for (const p of properties) {
  md += `| ${p.id} ${esc(p.property)} | ${p.requirement_state} | ${esc(p.overall_verdict)} | ${esc(p.method_allocation.kani_exhaustive_scope)} / ${esc(p.method_allocation.bounded_model_scope)} | ${esc(p.method_allocation.proptest_integration_scope)} | ${esc(p.method_allocation.lean_candidate_scope)} / ${esc(p.method_allocation.deferred_scope)} | ${esc(p.unproven_scope)} |\n`;
}
const closeoutProperties = properties.filter((p) => p.assurance_boundary_closeout);
if (closeoutProperties.length > 0) {
  const listCell = (items) => items.map((item) => `- ${esc(item)}`).join("<br>");
  md += `
## WAV PCM conversion/round-trip assurance boundary closeout

round-3 boundary analysis に従う再分類であり、新規 proof harness・runner 変更・runtime assurance の増加はない。canonical=247 / local=228 / legacy=19 / spike_excluded=12 / proptest=14 / deterministic=23 / properties=30 を維持する。bounded local Pass を overall Pass に読み替えない。[closeout evidence](../../evidence/al274-wav-pcm-conv-assurance-boundary-closeout/closeout.md)

| Property | proven bounded local evidence | measured-infeasible | deferred | accepted residual | product/contract gap | Required/NotRun |
| --- | --- | --- | --- | --- | --- | --- |
`;
  for (const p of closeoutProperties) {
    const closeout = p.assurance_boundary_closeout;
    md += `| ${p.id} | ${listCell(closeout.proven_bounded_local)} | ${listCell(closeout.measured_infeasible)} | ${listCell(closeout.deferred)} | ${listCell(closeout.accepted_residual)} | ${listCell(closeout.product_contract_gap)} | ${listCell(closeout.required_notrun)} |\n`;
  }
}

const pcmBoundaries = matrix.pcm_processing_boundaries;
md += `
## PCM の処理境界

WAV・MP4・AVI の無変換転送は全サンプルビットを保存する。精度変換は各段階の NaN → NaN と既存の非 NaN 精度を Required とし、NaN の符号・payload・quiet bit の変化だけを ${pcmBoundaries.precision_conversion_nan_representation} とする。DSP・解析・再生には処理別の非有限値契約を適用する。[契約と判定根拠](../../${pcmBoundaries.decision_path})

WAV の \`0x7f800001 → 0x7ff8000020000000 → 0x7fc00001\` は精度変換で許容する。無変換転送で同じ変化が起きれば不具合となる。旧 bit 同一性 assertion の Fail を保持し、現行の WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 は Required/NotRun とする。CBMC の固定 NaN 表現の診断は native bit 保存の保証と canonical 集計から除外する。[native negative witness](../al274-wav-nan-bits-proof/verification.md)・[Kani 診断](../al274-native-kani-float-semantics/verification.md)

| Property | 処理境界 | 検証範囲 | 要求状態 | verdict | 証拠・根拠 |
| --- | --- | --- | --- | --- | --- |
`;
for (const row of pcmBoundaries.rows) {
  md += `| ${row.property_ids.join(" / ") || "製品処理"} | ${row.boundary} | ${esc(row.scope)} | ${row.requirement_state} | ${row.verdict} | [参照](../../${row.evidence_path}) |\n`;
}
const mp4TableDesign = matrix.boundary_designs["MP4-TABLE-005"];
md += `
## MP4-TABLE-005 connection assembly

| connection | 事前条件 | 事後条件 | evidence | residual |
| --- | --- | --- | --- | --- |
`;
for (const row of mp4TableDesign.connection_assembly) {
  md += `| ${esc(row.id)} | ${esc(row.precondition)} | ${esc(row.postcondition)} | ${esc(row.evidence)} | ${esc(row.residual)} |
`;
}
md += `
${mp4TableDesign.overall_verdict_note}
`;
const mp4ExtractDesign = matrix.boundary_designs["MP4-PCM-EXTRACT-007"];
md += `\n[MP4-PCM-EXTRACT-007 の接続条件と NaN 判定](../../${mp4ExtractDesign.evidence_path})。既存 float scalar proof 2 件の Pass を Property 全体へ転用しない。\n`;
md += `\n[fixed small float C4/C5 の接続と入力領域](../../${mp4ExtractDesign.float_ordering.evidence_path})。全 wire bits の scalar proof と有限 alphabet の stream proof は別の保証である。\n`;
md += `\n[decode_pcm_bytes の channel/frame shape enum の接続と入力領域](../../${mp4ExtractDesign.decode_shape_enum.evidence_path})。stereo 2 frame の stream-order proof と channels×frames≤4 の bounded shape 列挙は別の保証である。\n`;
md += `\n[decode_pcm_bytes の channel/frame shape enum wide domain の接続と入力領域](../../${mp4ExtractDesign.decode_shape_enum_wide.evidence_path})。channels×frames≤4 の bounded shape 列挙と product 5..=6 の wide shape 列挙は別の保証である。\n`;
md += `\n[decode_pcm_bytes の validation→error 写像の接続と入力領域](../../${mp4ExtractDesign.decode_error.evidence_path})。shape enum の受理 shape 網羅と error/accept 境界の reason text・SampleFormat label は別の保証である。\n`;
md += `\n[fixed 2-entry first PCM selection の接続と入力領域](../../${mp4ExtractDesign.first_selection.evidence_path})。selection proof は scan order/stop rule のみを担い、parser whole-call symbolic proof や len4 以降へ転用しない。\n`;
md += `\n[C1/C2/C5 prefix-transition connection の接続と入力領域](../../${mp4ExtractDesign.connection_closure.evidence_path})。documented induction は machine-checked arbitrary-length theorem と同じ assurance kind ではない。\n`;
const mp4Theorem = mp4ExtractDesign.arbitrary_length_theorem;
md += `\n[任意長証明の境界](../../${mp4Theorem.evidence_path})と[C5 の補助モデル検証](../../${mp4Theorem.verification_path})。C1/C2 のモデルは各行の evidence を参照する。\n\n| 接続 | 検証対象 | 要求 | 判定 | 保証種別 |\n| --- | --- | --- | --- | --- |\n`;
for (const row of mp4Theorem.subboundaries) {
  md += `| ${esc(row.id)} | ${esc(row.domain ? `${row.target}。${row.domain}` : row.target)} | ${row.requirement_state} | ${row.verdict} | ${row.assurance_kind ?? "—"} |\n`;
}
for (const row of mp4Theorem.subboundaries.filter((row) => row.cost)) {
  md += `\n${row.invariant}。${row.residual}。post-revert は ${row.cost.elapsed_s} s / ${row.cost.max_rss_kib} KiB。Production Sync Commit は \`${row.sync_commit}\`。[境界](../../${row.evidence_path})・[検証](../../${row.verification_path})。\n`;
}
md += `\n## MP4-PCM-EXTRACT-007 connection assembly\n\n| connection | 事前条件 | 事後条件 | evidence | residual |\n| --- | --- | --- | --- | --- |\n`;
for (const row of mp4ExtractDesign.connection_assembly) {
  md += `| ${esc(row.id)} | ${esc(row.precondition)} | ${esc(row.postcondition)} | ${esc(row.evidence)} | ${esc(row.residual)} |\n`;
}
md += `\n${mp4ExtractDesign.overall_verdict_note}\n`;
md += `\n## Harness matrix\n\n| harness | class | Property | req | verdict | assurance | bound/domain | rerun | evidence | cost |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n`;
for (const r of rows) {
  const cost =
    r.cost.proof_elapsed_ms == null
      ? "proof完了costなし/欠測"
      : `${(r.cost.proof_elapsed_ms / 1000).toFixed(3)} s / ${r.cost.proof_max_rss_kb} KiB`;
  md += `| \`${r.harness}\` | ${r.canonical_classification} | ${r.property_ids.join("<br>")} | ${r.requirement_state} | ${r.verdict} | ${r.assurance_kind} | ${esc(r.bound)} | ${r.rerun_group ?? "legacyのみ"} | \`${r.evidence_path}\` | ${esc(cost)} |\n`;
}
md += `\n## Spike exclusion\n\n\`spike_\` harness ${spike.length}件は ablation/solver/stub比較の実験資産であり、canonical registry・coverage・assurance集計へ混ぜない: ${spike.map((x) => `\`${x}\``).join(", ")}。\n`;
md += `\n## 境界の要約\n\n- Kaniで網羅的に証明するのは、scalar/fixed-width/finite composition、fixed prefix extraction、single-step boundary、3要素程度までの finite compositionである。\n- bounded modelに留めるのは、scan、movi/strl/packet/table/capture/copy の small compositionである。4件以上、任意長、dynamic Vec、深いwalkerへ拡張しない。\n- proptest/integration/fuzzingへ委ねるのは、writer/reader round-trip、corruption/truncation、partial ingest、構造facts、広い生成空間である。Fuzzingは現行 Required laneではない。\n- Lean candidateは任意長 scan termination、timing accumulation、u64 overflow invariant、bit-level PCM conversionの数学的性質に限定して評価する。採否は未決定で Required assuranceではない。\n- dynamic arbitrary length、parser integration、公開 API 全体 no-panic、diagnostics、I/O、allocationは local proof Passの範囲に含めない。\n`;
if (matrix.cost_matrix?.assurance_pack) {
  const pack = matrix.cost_matrix.assurance_pack;
  md += `
<!-- al274-cost-matrix-completion:start -->
## Controlled assurance-pack cost measurement

最新の controlled lane は \`${pack.run_id}\` (${matrix.cost_matrix.run?.lane_started_at ?? "unknown"})。wall time ${(pack.lane_wall_time_ms / 1000).toFixed(3)} s、selected member ${pack.selected_member_count}、recorded attempt ${pack.recorded_attempt_count}、missing ${pack.missing_attempts.length}。詳細は \`${pack.evidence_path}\` と \`evidence/al274-cost-matrix-completion/cost-measurement.md\`。

<!-- al274-cost-matrix-completion:end -->
`;
}

for (const [g, c] of Object.entries(groupCost)) {
  if (c.verdict === "pass") continue;
  if (md.includes(`${g} Pass`))
    throw new Error(
      `coverage-matrix: group ${g} has current verdict ${c.verdict} but renders as unqualified Pass; qualify historical/fresh separation`,
    );
}
fs.writeFileSync(path.join(outDir, "coverage-matrix.md"), md);

let cost = `# AL#274 assurance-cost matrix\n\nこの表は観測済み proof/group の費用を記録する。[完全 cost matrix の設計](cost-matrix-design.md)は Property/assurance pack、legacy inventory、mutation、cache/lane、再実行シナリオと比較条件を定義する。Property/pack aggregate の未計測項目は null/unmeasured のまま残し、欠測を補間しない。旧 whole-call timeout は proof 完了時間に含めない。\n\n## Group別 canonical/post-revert cost\n\n| group | lane | verdict | proofs | total elapsed | max RSS | 再実行costの解釈 | comparability |\n| --- | --- | --- | ---: | ---: | ---: | --- | --- |\n`;
for (const [g, c] of Object.entries(groupCost)) {
  cost += `| \`${g}\` | ${c.lane} | ${c.verdict} | ${c.verified_proofs}/${c.selected_proofs} | ${(c.total_elapsed_ms / 1000).toFixed(3)} s | ${c.max_observed_rss_kb} KiB | 対応Property変更時にこのgroupだけを選択再実行できる | comparable within same runner/environment/lane only |\n`;
}
cost += `
## MP4 table finite-shape historical/current separation

\`mp4-table-finite-shape\` の current fresh verdict は proof-cost decomposition 後に 6/6 Pass で、\`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact\` は canonical group 内で 160.363 s / 3511388 KiB、standalone target measurement で 47.657 s / 3514068 KiB だった。state space は standalone measurement で 128707 steps / 5989 VCC / 858 remaining VCC である。historical pre-refactor evidence は同 harness 35.127 s / 3610864 KiB、group 67.644 s / 3610864 KiB の Pass だが、current implementation の fresh verdict ではない。pre-change current implementation は 163936 steps / 6727 VCC / 1428 remaining VCC へ増えて verdict 未到達だった。timeout/inconclusive solver record は coverage に数えない。
`;
cost += `\n## 実装済み proof familyの要点\n\n| family | canonical/post-revert cost | cost判断 |\n| --- | --- | --- |\n| WAV PCM integer conversion | pre-mutation 31.093 s / 320680 KiB、post-revert 25.610 s / 320196 KiB | width別 4 proof の選択再実行は約26秒級。cache条件差を速度比へ使わない |
| WAV PCM float conversion | spike f32 0.456 s solver / 6.92 s wall / 320296 KiB、f64 0.158 s solver / 8.93 s wall / 313784 KiB。canonical final 14.427 s / 317700 KiB | fixed symbolic byte storage の全 bit patternでも solver cost は小さく、5分/4GiB予算内。f32 NaN は payload/sign exactness を主張しない分類証明 |
| WAV writer integer encode | 上表の post-revert 3 proof。単独 solver spike と decode 3 group の近傍再実行コストは [slice verification](../al274-wav-writer-integer-encode-proof/verification.md) | 全 f64 bit pattern の scalar encode と wire byte exactness を照合。legacy S16/S24/S32 writer whole-call は表現可能値での round-trip を対象とし、600 s trial は 631–632 s で timeout（symex 中の RSS 2.1–2.2 GiB、peak ではない）。保証も計測条件も違い、速度比は算出しない |
| WAV writer float encode | 上表の post-revert 2 proof。spike と近傍再実行コストは [slice verification](../al274-wav-writer-float-encode-proof/verification.md) | 全 f64 bit pattern の scalar encode を照合。legacy Float32 whole-call round-trip trial は 947 s で timeout（symex 中の 2.4 GiB は peak ではない）、Float64 trial の完了値はない。保証と計測条件が異なるため速度比は算出しない |
| MP4 PCM declaration/capability | initial 21.483 s / 336772 KiB、post-revert 19.373 s / 315984 KiB | cache条件差は保証差ではない。選択再実行は約20秒級 |\n| MP4 table chunk-map | proof-cost decomposition後 regression 480.221 s / 2595048 KiB。過去の post-rebase selective regression は 812.389 s / 2583104 KiB、adapter前 canonical entrypoint は 580.185 s / 2596916 KiB、post-revert direct runner は 151.571 s / 2596700 KiB | compositional familyはpassするが、len2/chunks3 proofが高cost。entrypoint/direct/selective laneとcache条件を同一視しない。direct dynamic trialのabort値は完了costにしない |\n| MP4 PCM scalar extraction/integer conversion | initial 179.887 s / 429548 KiB、post-revert 39.997 s / 429148 KiB | cacheが温まったpost-revertは約40秒。両条件を混ぜた速度比は計算しない |\n| MP4 PCM stream-copy | canonical 254.409 s / 3525628 KiB、post-revert 383.199 s / 3526920 KiB | first-error proofがcost cliff。3 entry/10 byte/最大6 byte outputでも max RSS 3526920 KiB(約3.53 GB、約3.36 GiB)に達した |
| MP4 PCM decode validation/ordering | canonical 84.794 s / 507316 KiB、post-revert 89.121 s / 507660 KiB | symbolic shape selector を固定 stereo/two-frame へ structural split したことで production decode stream proof が予算内に入った。mono/他 frame 数・任意長は未証明 |\n| MP4 PCM connection prefix-transition | 上表の mp4-pcm-connection 4 proof（proof-cost decomposition後 regression 264.471 s / 3081532 KiB、過去の post-rebase selective regression 542.728 s / 3080248 KiB） | C1/C2/C5 の 1 step proof を production seam で実施。任意長は独立モデルの帰納義務と parser oracle に分け、表の完了時間を任意長 proof の cost に転用しない |
| MP4 C1 caller adapter | proof-cost decomposition後 regression 83.282 s / 4217712 KiB | step proof が任意 prefix/full scalarのため max RSS 4217712 KiB（約4.02 GiB）と高cost。terminal proofとの分割で branch explosion を抑えたが、outer loop 任意長 proof のcostではない。現行 regression lane の実測であり、OL1b時点の post-revert canonical lane や mutation lane とは cache/入力条件が異なるため速度比を保証根拠にしない |
| MP4 C1 spc=2 outer seam | proof-cost decomposition後 regression 42.017 s / 394084 KiB | len4 fixed・position case split・empty initial stateへの structural split で 4 proof を実用予算内に収めた。arbitrary prefix/whole-loop composition のcostではなく、他 lenや spc>=3 へ転用しない |\n| AVI PCM integration | 上表の avi-pcm-integration 3 proof | 先行 wb 連結は byte copy まで。新 proof は mono 1 sample と固定異常入力を実 decoder まで通す。旧 whole-call は timeout で計測条件も異なる。[検証証跡](../al274-avi-pcm-conversion-proof/verification.md) |
| AVI Float32 NaN stereo 接続 | 上表の avi-pcm-nan 1 proof | mono の有限 float proof に対し、先頭 channel の全 Float32 NaN 語を stereo 2 frame の実 WAVEFORMATEX decoder へ接続する。異なる入力領域の追加費用として記録する。[検証証跡](../al274-nan-classification-integration/verification.md) |\n\n## stream-copy cost cliff\n\n\`mp4_extract_sample_bytes_first_error_bounded_exact\` は post-revert で 259.420 s・3526920 KiBだった。Specで「約3.53 GiB」と呼ばれている値は、正確には 3526920 KiB、十進では約3.53 GB、二進では約3.36 GiBである。重要なのは単位の丸めではなく、3 entry・10 byte data・選択ごと最大2 byteという小さい bounded streamでも 4 GiB未満の設計天井へ比較的近いことである。\n\nこの事実から、4+ entries、任意長 Vec、multi-chunk table materialization、float conversion、frame/interleaving、parser integrationへ直接拡張しない。拡張には、memoryを支配する cross product/oracle/production loop分解の再設計が先である。\n\n## 旧 whole-call proofとの比較不能条件\n\n- 旧 canonical laneは 1500 秒/proofで 20/21 が timeoutした。timeout到達は proof完了コストではない。\n- trial capは 600/900/1200 秒、canonical capは1500秒であり、条件が異なる。\n- 旧RSSの多くは進行中サンプルで、新規local proofは \`/usr/bin/time -v\` のmax RSSである。\n- 保証範囲も違う。旧proofはwriter/container/allocation/fmtを含むwhole-callで、新規proofは狭いlocal seamである。\n- したがって速度比・メモリ削減率は計算しない。comparableなのは同一group内の選択再実行costだけである。partialなのはdetect_format small proof程度で、boundary差を考慮しても直接比較はしない。\n\n## 次のimplementation candidate(実装しない前提の優先順位)

production \`decode_pcm_bytes\` の mid-sample/mid-frame validation と fixed small integer stream order/interleaving proof は PR #313 で実装済み。WAV-PCM-LAYOUT-006 scalar validation は PR #316、WAV-PCM-CONV-007 integer decode は PR #319、float decode は PR #321 で実証した。writer integer / float encode scalar は全 \`f64\` bit pattern を実用予算内で照合できた。次候補は MP4/AVI residual の個別 boundary analysis である。mono/他 frame 数・任意長 stream は decode validation/ordering の residual として別途評価する。

MP4 float scalar decode は既存 integer/stream-copy proof へ合成せず、独立した 2 proof で両 endian を検証した。選択再実行コストは上表、spike・mutation・近傍との限定比較は [slice verification](../al274-mp4-pcm-float-conversion-proof/verification.md) を参照する。旧 MP4 whole-call proof の timeout を完了時間として速度比に使わない。

MP4 float C4/C5 ordering は \`mp4-pcm-decode\` の選択再実行に 2 件を追加した。上表は post-revert の 7 件の費用であり、旧 validation/integer の 5 件や float scalar の 2 件とは保証範囲が異なる。幅別の費用と近傍 regression は [slice verification](../al274-mp4-pcm-float-order-proof/verification.md) を参照する。

4+ entries や任意長 stream への直接拡張は今回実装しない。必要な接続条件を先に定義し、実行戦術は後続 slice で評価する。
`;
if (matrix.cost_matrix?.assurance_pack) {
  const pack = matrix.cost_matrix.assurance_pack;
  const comparisons = matrix.cost_matrix.comparisons ?? [];
  const scenarios = matrix.cost_matrix.rerun_scenarios ?? [];
  cost += `
<!-- al274-cost-matrix-completion:start -->
## Controlled assurance-pack comparison judgments

controlled lane \`${pack.run_id}\` の wall time ${(pack.lane_wall_time_ms / 1000).toFixed(3)} s、attempt elapsed sum ${pack.observed_attempt_elapsed_ms == null ? "null" : `${(pack.observed_attempt_elapsed_ms / 1000).toFixed(3)} s`}、observed max RSS ${pack.max_observed_rss_kb ?? "null"} KiB。lane process-tree peak RSSは未計測。

| comparison | classification | reason |
| --- | --- | --- |
`;
  for (const c of comparisons)
    cost += `| ${c.comparison_id} | ${c.classification} | ${esc(c.reason)} |
`;
  cost += `
## Defined rerun scenarios

| scenario | impacted Property | members | expected measured attempt elapsed | completed proof cost | max RSS |
| --- | --- | --- | ---: | ---: | ---: |
`;
  for (const r of scenarios) {
    cost += `| ${r.scenario_id} | ${r.impacted_properties.join("<br>")} | ${r.selected_members.map((m) => `\`${m}\``).join("<br>")} | ${r.expected_cost.observed_attempt_elapsed_ms == null ? "null" : `${(r.expected_cost.observed_attempt_elapsed_ms / 1000).toFixed(3)} s`} | ${r.expected_cost.completed_proof_cost_ms == null ? "null" : `${(r.expected_cost.completed_proof_cost_ms / 1000).toFixed(3)} s`} | ${r.expected_cost.max_observed_rss_kb ?? "null"} KiB |
`;
  }
  cost += `
<!-- al274-cost-matrix-completion:end -->
`;
}

fs.writeFileSync(path.join(outDir, "cost-comparison.md"), cost);
console.log(
  `wrote matrix: harnesses=${rows.length}, local=${matrix.counts.canonical_local}, legacy=${matrix.counts.legacy_inventory}, spike=${spike.length}, proptest=${proptest.length}`,
);
