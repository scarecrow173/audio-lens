// AL#274 coverage matrix の fail-closed 検査。
// tools/run-formal-kani.mjs と formal test を read-only で解析し、matrix 側の
// unknown harness・漏れ・重複・spike 混入・evidence path 欠損を検出する。

import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { bytes, pinned, verifySource } from "./pinned-inputs.mjs";

if (process.argv.includes("--verify-source")) verifySource();

const repo = process.cwd();
const matrixPath = "tools/formal/coverage-matrix.json";
const errors = [];
const warnings = [];
function fail(msg) {
  errors.push(msg);
}
function warn(msg) {
  warnings.push(msg);
}
function exists(p) {
  return pinned(p) || fs.existsSync(path.join(repo, p));
}
function read(p) {
  return bytes(p).toString("utf8");
}

if (!exists(matrixPath)) fail(`${matrixPath} が存在しない`);
const matrix = exists(matrixPath) ? JSON.parse(read(matrixPath)) : null;
const runnerPath = "tools/run-formal-kani.mjs";
if (!exists(runnerPath)) fail(`${runnerPath} が存在しない`);
const runner = exists(runnerPath) ? read(runnerPath) : "";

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
  for (const m of body.matchAll(/"([^"]+)":\s*([A-Z0-9_]+)/g)) groups[m[1]] = arrayConst(m[2]);
  return groups;
}
function unique(xs) {
  return [...new Set(xs)];
}
function sameSet(a, b) {
  const aa = unique(a),
    bb = unique(b);
  return aa.length === bb.length && aa.every((x) => bb.includes(x));
}
function diff(a, b) {
  return unique(a).filter((x) => !b.includes(x));
}
function proptestNames(file) {
  const text = read(file);
  const names = [];
  let cursor = 0;
  while (true) {
    const start = text.indexOf("proptest! {", cursor);
    if (start < 0) break;
    const open = text.indexOf("{", start);
    let depth = 0;
    let end = -1;
    for (let i = open; i < text.length; i++) {
      if (text[i] === "{") depth++;
      if (text[i] === "}") {
        depth--;
        if (depth === 0) {
          end = i;
          break;
        }
      }
    }
    if (end < 0) throw new Error(`unclosed proptest block in ${file}`);
    const block = text.slice(open, end);
    for (const m of block.matchAll(/fn\s+([A-Za-z0-9_]+)\s*\(/g)) names.push(m[1]);
    cursor = end + 1;
  }
  return names;
}

let runnerHarnesses = [];
let groups = {};
try {
  runnerHarnesses = arrayConst("HARNESSES");
  groups = groupMembers();
} catch (e) {
  fail(`runner registry parse failure: ${e.message}`);
}

if (matrix) {
  if (matrix.schema !== "al274-kani-coverage-matrix/v1") fail(`schema mismatch: ${matrix.schema}`);
  const rows = matrix.harnesses ?? [];
  const names = rows.map((r) => r.harness);
  if (unique(names).length !== names.length) {
    const seen = new Set();
    for (const n of names) {
      if (seen.has(n)) fail(`matrix duplicate harness: ${n}`);
      seen.add(n);
    }
  }
  for (const n of diff(names, runnerHarnesses)) fail(`matrix unknown harness: ${n}`);
  for (const n of diff(runnerHarnesses, names)) fail(`matrix missing canonical harness: ${n}`);
  if (runnerHarnesses.length !== 247)
    fail(`runner canonical harness count mismatch: ${runnerHarnesses.length}`);
  if (matrix.counts?.canonical_harnesses !== 247)
    fail(`matrix canonical count mismatch: ${matrix.counts?.canonical_harnesses}`);

  const classifications = rows.map((r) => r.canonical_classification);
  const countOf = (x) => classifications.filter((c) => c === x).length;
  if (countOf("canonical local") !== 228)
    fail(`canonical local count mismatch: ${countOf("canonical local")}`);
  if (countOf("legacy inventory") !== 19)
    fail(`legacy inventory count mismatch: ${countOf("legacy inventory")}`);
  if (matrix.counts?.canonical_local !== 228) fail("matrix.counts.canonical_local mismatch");
  if (matrix.counts?.legacy_inventory !== 19) fail("matrix.counts.legacy_inventory mismatch");

  const allowedClassification = new Set([
    "canonical local",
    "legacy inventory",
    "Deferred",
    "retired-candidate",
  ]);
  const allowedRequirement = new Set(["Required", "Deferred", "NotApplicable"]);
  const allowedAssurance = new Set(["Bounded Exhaustive", "Property Tested", "Model", "None"]);
  const propertyIds = new Set((matrix.properties ?? []).map((p) => p.id));
  if (propertyIds.size !== 30) fail(`property count/id uniqueness mismatch: ${propertyIds.size}`);
  const requiredFields = [
    "harness",
    "property_ids",
    "production_subject",
    "canonical_classification",
    "requirement_state",
    "verdict",
    "assurance_kind",
    "input_state_domain",
    "bound",
    "assume_stub",
    "boundary_split",
    "connection_conditions",
    "unproven_scope",
    "mutation_evidence",
    "evidence_path",
    "cost",
  ];
  for (const row of rows) {
    for (const f of requiredFields) if (row[f] == null) fail(`${row.harness}: missing field ${f}`);
    if (!allowedClassification.has(row.canonical_classification))
      fail(`${row.harness}: bad classification ${row.canonical_classification}`);
    if (!allowedRequirement.has(row.requirement_state))
      fail(`${row.harness}: bad requirement state ${row.requirement_state}`);
    if (!allowedAssurance.has(row.assurance_kind))
      fail(`${row.harness}: bad assurance kind ${row.assurance_kind}`);
    for (const id of row.property_ids ?? [])
      if (!propertyIds.has(id)) fail(`${row.harness}: unknown property id ${id}`);
    for (const key of ["Harness", "Input Domain", "Boundary"])
      if (!row.boundary_split?.[key]) fail(`${row.harness}: missing boundary split ${key}`);
    if (!Array.isArray(row.unproven_scope) || row.unproven_scope.length === 0)
      fail(`${row.harness}: empty unproven_scope`);
    if (!row.cost?.comparability) fail(`${row.harness}: missing cost comparability`);
    if (!exists(row.evidence_path))
      fail(`${row.harness}: evidence_path missing ${row.evidence_path}`);
    if (row.mutation_evidence?.evidence_path && !exists(row.mutation_evidence.evidence_path))
      fail(`${row.harness}: mutation evidence path missing ${row.mutation_evidence.evidence_path}`);
    if (row.canonical_classification === "canonical local") {
      if (!row.rerun_group) fail(`${row.harness}: canonical local row lacks rerun_group`);
      if (row.requirement_state !== "Required")
        fail(`${row.harness}: canonical local proof must remain Required in this matrix`);
      if (row.assurance_kind !== "Bounded Exhaustive")
        fail(`${row.harness}: canonical local proof must be Bounded Exhaustive`);
      if (row.mutation_evidence?.status !== "Pass" || !row.mutation_evidence?.evidence_path)
        fail(`${row.harness}: canonical local proof lacks passing mutation-detection evidence`);
      if (row.verdict !== "Pass") {
        const finiteShapeHistoricalNotRun =
          row.rerun_group === "mp4-table-finite-shape" &&
          row.harness === "mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact" &&
          row.verdict === "NotRun" &&
          row.current_fresh_verdict?.status === "NotRun" &&
          row.historical_evidence?.status === "Pass" &&
          row.historical_evidence?.evidence_path &&
          exists(row.historical_evidence.evidence_path);
        if (!finiteShapeHistoricalNotRun)
          fail(
            `${row.harness}: canonical local matrix verdict is not Pass (${row.verdict}); do not infer missing execution as Pass`,
          );
      }
    }
    if (row.canonical_classification === "legacy inventory" && row.rerun_group != null)
      fail(`${row.harness}: legacy row must not have local rerun group`);
  }

  const matrixGroupMembers = {};
  for (const row of rows)
    if (row.rerun_group) {
      matrixGroupMembers[row.rerun_group] ??= [];
      matrixGroupMembers[row.rerun_group].push(row.harness);
    }
  for (const [group, members] of Object.entries(groups)) {
    for (const h of members)
      if (!runnerHarnesses.includes(h))
        fail(`runner group ${group} references unknown harness ${h}`);
    if (!sameSet(matrixGroupMembers[group] ?? [], members)) {
      fail(
        `runner group membership mismatch ${group}: runner-only=${diff(members, matrixGroupMembers[group] ?? [])} matrix-only=${diff(matrixGroupMembers[group] ?? [], members)}`,
      );
    }
  }
  for (const group of Object.keys(matrixGroupMembers))
    if (!groups[group]) fail(`matrix unknown rerun group ${group}`);

  const canonicalLocalNames = rows
    .filter((r) => r.canonical_classification === "canonical local")
    .map((r) => r.harness);
  const flattenedGroupMembers = unique(Object.values(groups).flat());
  if (!runner.includes('const ASSURANCE_PACK_GROUP = "assurance-pack";'))
    fail("runner missing assurance-pack alias");
  if (!sameSet(flattenedGroupMembers, canonicalLocalNames)) {
    fail(
      `assurance-pack member mismatch: runner-only=${diff(flattenedGroupMembers, canonicalLocalNames)} matrix-only=${diff(canonicalLocalNames, flattenedGroupMembers)}`,
    );
  }

  const spikeText =
    read("crates/al-media/tests/formal_wav.rs") +
    "\n" +
    read("crates/al-media/tests/formal_containers.rs");
  const spikeActual = unique(
    [...spikeText.matchAll(/fn\s+(spike_[A-Za-z0-9_]+)\s*\(/g)].map((m) => m[1]),
  ).sort();
  const spikeMatrix = (matrix.spike_excluded ?? []).map((x) => x.name).sort();
  if (!sameSet(spikeActual, spikeMatrix))
    fail(
      `spike exclusion mismatch: actual-only=${diff(spikeActual, spikeMatrix)} matrix-only=${diff(spikeMatrix, spikeActual)}`,
    );
  for (const s of spikeMatrix) {
    if (runnerHarnesses.includes(s)) fail(`spike harness in canonical registry: ${s}`);
    if (names.includes(s)) fail(`spike harness in coverage rows: ${s}`);
  }
  if (matrix.counts?.spike_excluded !== 12)
    fail(`spike count mismatch: ${matrix.counts?.spike_excluded}`);

  let actualProptest = [];
  try {
    actualProptest = [
      ...proptestNames("crates/al-media/tests/formal_wav.rs"),
      ...proptestNames("crates/al-media/tests/formal_containers.rs"),
    ];
  } catch (e) {
    fail(`proptest parse failure: ${e.message}`);
  }
  const matrixProptest = (matrix.proptest ?? []).map((x) => x.name);
  if (!sameSet(actualProptest, matrixProptest))
    fail(
      `proptest inventory mismatch: actual-only=${diff(actualProptest, matrixProptest)} matrix-only=${diff(matrixProptest, actualProptest)}`,
    );
  if (matrixProptest.length !== 14) fail(`proptest count mismatch: ${matrixProptest.length}`);
  if (matrix.counts?.proptest !== 14) fail("matrix.counts.proptest mismatch");
  for (const p of matrix.proptest ?? []) {
    if (!exists(p.file)) fail(`proptest file missing: ${p.file}`);
    if (!read(p.file).includes(`fn ${p.name}`)) fail(`proptest not found in file: ${p.name}`);
    for (const id of p.property_ids ?? [])
      if (!propertyIds.has(id)) fail(`proptest ${p.name}: unknown property id ${id}`);
  }
  const deterministic = matrix.deterministic_regressions ?? [];
  if (deterministic.length !== 23)
    fail(`deterministic regression count mismatch: ${deterministic.length}`);
  for (const d of deterministic) {
    if (matrixProptest.includes(d.name))
      fail(`deterministic regression counted as proptest: ${d.name}`);
    if (!read(d.file).includes(`fn ${d.name}`))
      fail(`deterministic regression not found: ${d.name}`);
  }

  for (const [group, gc] of Object.entries(matrix.group_costs ?? {})) {
    if (!groups[group]) fail(`group_costs unknown group ${group}`);
    if (!exists(gc.evidence_path))
      fail(`group_costs evidence missing for ${group}: ${gc.evidence_path}`);
    if (typeof gc.total_elapsed_ms !== "number") fail(`group_costs missing elapsed for ${group}`);
    if (typeof gc.max_observed_rss_kb !== "number")
      fail(`group_costs missing max RSS for ${group}`);
  }
  for (const floatGroup of [
    "wav-fmt",
    "wav-writer-structure",
    "wav-writer-float-encode",
    "mp4-pcm-float-conversion",
    "mp4-pcm-decode",
    "mp4-pcm-connection",
    "avi-pcm-integration",
    "avi-pcm-nan",
  ]) {
    const floatVerdictPath = matrix.group_costs?.[floatGroup]?.evidence_path;
    if (!floatVerdictPath || !exists(floatVerdictPath)) {
      fail(`${floatGroup}: missing canonical lane verdict`);
    } else {
      const lane = JSON.parse(read(floatVerdictPath));
      if (lane.verdict !== "pass") fail(`${floatGroup}: canonical lane is not pass`);
      if (
        ["wav-fmt", "wav-writer-structure"].includes(floatGroup) &&
        (!sameSet(lane.details?.map((d) => d.harness) ?? [], groups[floatGroup]) ||
          lane.cost_summary?.verified_proofs !== 2)
      )
        fail(`${floatGroup}: selected lane must verify exactly the two registered proofs`);
      if (
        floatGroup === "mp4-pcm-decode" &&
        (groups[floatGroup]?.length !== 7 ||
          !sameSet(lane.details?.map((d) => d.harness) ?? [], groups[floatGroup]) ||
          lane.cost_summary?.verified_proofs !== 7)
      )
        fail(`${floatGroup}: selected lane must verify the seven registered proofs`);
      if (
        floatGroup === "mp4-pcm-connection" &&
        (groups[floatGroup]?.length !== 4 ||
          !sameSet(lane.details?.map((d) => d.harness) ?? [], groups[floatGroup]) ||
          lane.cost_summary?.verified_proofs !== 4)
      )
        fail(`${floatGroup}: selected lane must verify the four registered connection proofs`);
      if (
        floatGroup === "avi-pcm-integration" &&
        (groups[floatGroup]?.length !== 3 ||
          !sameSet(lane.details?.map((d) => d.harness) ?? [], groups[floatGroup]) ||
          lane.cost_summary?.verified_proofs !== 3)
      )
        fail(`${floatGroup}: selected lane must verify the three registered AVI proofs`);
      if (
        floatGroup === "avi-pcm-nan" &&
        (groups[floatGroup]?.length !== 1 ||
          !sameSet(lane.details?.map((d) => d.harness) ?? [], groups[floatGroup]) ||
          lane.cost_summary?.verified_proofs !== 1)
      )
        fail(`${floatGroup}: selected lane must verify the registered AVI NaN proof`);
      if (
        floatGroup === "mp4-pcm-float-conversion" &&
        (!(
          lane.cost_summary?.total_elapsed_ms > 0 && lane.cost_summary.total_elapsed_ms <= 600000
        ) ||
          lane.cost_summary?.verified_proofs !== 2)
      )
        fail(`${floatGroup}: selected lane missing required proofs or exceeded budget`);
      for (const harness of groups[floatGroup] ?? []) {
        const detail = lane.details?.find((d) => d.harness === harness);
        const rawPath = path.join(path.dirname(floatVerdictPath), `kani-${harness}.txt`);
        if (
          !detail?.ok ||
          detail.status !== 0 ||
          detail.timedOut ||
          !(detail.elapsed_ms > 0 && detail.elapsed_ms <= 600000) ||
          !(detail.max_rss_kb > 0 && detail.max_rss_kb < 4194304) ||
          !exists(rawPath) ||
          !/^VERIFICATION:- SUCCESSFUL\r?$/m.test(read(rawPath))
        ) {
          fail(`${harness}: missing successful result line or proof exceeded budget`);
        }
      }
    }
  }
  // 過去の matrix と inputs.lock は固定し、現行 wav.rs の再検証だけを別に照合する。
  const wavEvidence = "tools/formal/wav-current";
  const mutationLedger = `${wavEvidence}/mutation-ledger.json`;
  const nativeLedger = `${wavEvidence}/native-checks.json`;
  if (!exists(mutationLedger) || !exists(nativeLedger)) {
    fail("WAV selective closure lacks mutation/native ledger");
  } else {
    const digest = (file) =>
      crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
    const hash = digest("crates/al-media/src/wav.rs");
    if (
      digest(mutationLedger) !==
        "338b5d30eb8265c3ab557c2f0a7dc78e7a23a5e7da5175602da1923d027019c2" ||
      digest(nativeLedger) !== "2a0787d4a33a36001e410e4a6b3cca4ce4a2f55fb554865b945c7d5a2ce3f932"
    )
      fail("WAV ledger digest mismatch");
    const mutations = JSON.parse(read(mutationLedger));
    if (
      !sameSet(
        mutations.map((m) => m.id),
        ["fmt-duplicate", "fmt-presence", "writer-header", "writer-padding", "writer-riff-size"],
      )
    )
      fail("WAV selective mutation inventory mismatch");
    for (const m of mutations) {
      const raw = `${m.evidence_path}/kani-${m.harness}.txt`;
      if (
        !m.detected ||
        !m.byte_for_byte_revert ||
        m.exit_code !== 1 ||
        m.original_sha256 !== hash ||
        m.restored_sha256 !== hash ||
        m.post_revert?.harness !== m.harness ||
        m.post_revert.status !== 0 ||
        m.post_revert.result !== "VERIFICATION:- SUCCESSFUL" ||
        !exists(raw) ||
        digest(raw) !== m.log_sha256 ||
        !/Status: FAILURE/.test(read(raw)) ||
        !/^VERIFICATION:- FAILED\r?$/m.test(read(raw))
      )
        fail(`WAV mutation lacks assertion failure or exact restoration: ${m.id}`);
    }
    const native = JSON.parse(read(nativeLedger));
    for (const task of ["fmt", "check", "lint", "test", "test-formal"]) {
      const run = native.find((r) => r.task === task);
      if (
        run?.exit_code !== 0 ||
        run.source_sha256 !== hash ||
        !exists(run.log) ||
        digest(run.log) !== run.log_sha256
      )
        fail(`WAV final native check missing or stale: ${task}`);
    }
    for (const id of ["WAV-FMT-005", "WAV-WRITER-009"]) {
      const p = matrix.properties?.find((p) => p.id === id);
      if (p?.requirement_state !== "Required" || p?.overall_verdict !== "Pass")
        fail(`${id}: Required selective local closure must have actual proof/oracle evidence`);
    }
  }
  if (!Array.isArray(matrix.approval_required_decisions))
    fail("approval_required_decisions is not an array");

  const extract = matrix.properties?.find((p) => p.id === "MP4-PCM-EXTRACT-007");
  const nanDesign = matrix.boundary_designs?.["WAV-PCM-CONV-007"];
  const pcm = matrix.pcm_processing_boundaries;
  const pcmRows = pcm?.rows ?? [];
  const pcmKinds = [
    "transparent same-format transfer",
    "precision conversion",
    "DSP/analysis/playback",
  ];
  if (
    !pcm?.decision_path ||
    !exists(pcm.decision_path) ||
    pcm.precision_conversion_nan_representation !== "Accepted residual" ||
    !sameSet(
      pcmRows.map((row) => row.boundary),
      pcmKinds,
    ) ||
    pcmRows.some(
      (row) =>
        row.requirement_state !== "Required" ||
        !["Pass", "NotRun"].includes(row.verdict) ||
        !row.scope ||
        !row.evidence_path ||
        !exists(row.evidence_path) ||
        row.property_ids.some((id) => !matrix.properties.some((p) => p.id === id)) ||
        (row.verdict === "Pass" && row.evidence_path === pcm.decision_path),
    ) ||
    pcmRows.some((row) => row.boundary === "DSP/analysis/playback" && row.verdict !== "NotRun")
  ) {
    fail("PCM processing boundary classification, verdict or evidence mismatch");
  }
  for (const id of ["WAV-PCM-CONV-007", "WAV-ROUNDTRIP-010"]) {
    const property = matrix.properties?.find((p) => p.id === id);
    if (property?.requirement_state !== "Required" || property?.overall_verdict !== "NotRun")
      fail(`${id}: revised PCM contract requires pending integration verification`);
    const closeout = property?.assurance_boundary_closeout;
    if (!closeout) {
      fail(`${id}: missing assurance boundary closeout classification`);
      continue;
    }
    const closeoutKeys = [
      "evidence_path",
      "runtime_assurance_delta",
      "proven_bounded_local",
      "measured_infeasible",
      "deferred",
      "accepted_residual",
      "product_contract_gap",
      "required_notrun",
    ];
    if (!sameSet(Object.keys(closeout), closeoutKeys))
      fail(`${id}: assurance boundary closeout keys mismatch`);
    if (closeout.runtime_assurance_delta !== "none")
      fail(`${id}: closeout must not claim a runtime assurance increase`);
    if (!closeout.evidence_path || !exists(closeout.evidence_path))
      fail(`${id}: closeout evidence missing: ${closeout.evidence_path}`);
    for (const key of closeoutKeys.filter(
      (key) => !["evidence_path", "runtime_assurance_delta"].includes(key),
    ))
      if (!Array.isArray(closeout[key]) || closeout[key].length === 0)
        fail(`${id}: closeout ${key} must be a non-empty array`);
    if (!closeout.accepted_residual?.some((item) => item.includes("NaN sign/payload/quiet bit")))
      fail(`${id}: NaN accepted residual classification missing`);
    if (
      !closeout.product_contract_gap?.some((item) =>
        item.includes("transparent same-format transfer API"),
      ) ||
      !closeout.product_contract_gap?.some((item) => item.includes("PcmU8/PcmS8"))
    )
      fail(`${id}: product-contract gap classification missing`);
    if (!closeout.required_notrun?.some((item) => item.includes(`${id} overall`)))
      fail(`${id}: overall Required/NotRun classification missing`);
    if (id === "WAV-PCM-CONV-007") {
      for (const token of [
        "mono Ok-path symbolic bounded sample count",
        "symbolic bounded data length",
        "symbolic fmt field",
        "unsupported fmt",
      ])
        if (!closeout.measured_infeasible?.some((item) => item.includes(token)))
          fail(`${id}: measured-infeasible classification missing ${token}`);
      for (const token of [
        "decode scalar helper",
        "writer scalar encode",
        "bounded shape enum",
        "concrete representative mid-frame reject",
      ])
        if (!closeout.proven_bounded_local?.some((item) => item.includes(token)))
          fail(`${id}: proven bounded local classification missing ${token}`);
      const shapeEnum = closeout.proven_bounded_local?.find((item) =>
        item.includes("bounded shape enum"),
      );
      if (
        !shapeEnum?.includes("19 shape") ||
        !shapeEnum?.includes("(2,2)") ||
        shapeEnum.includes("20 shape ×")
      )
        fail(
          `${id}: shape enum boundary must attribute 19 shapes plus fixed stereo (2,2) stream-order proofs`,
        );
      const mono = closeout.measured_infeasible?.find((item) =>
        item.includes("mono Ok-path symbolic bounded sample count"),
      );
      if (!mono?.includes("width8") || !mono?.includes("K=9") || mono.includes("width8 K=12"))
        fail(`${id}: width8 measured-infeasible evidence must use the K=9 per-width lane`);
      if (
        !closeout.deferred?.some(
          (item) =>
            item.includes("ZeroLayout") &&
            item.includes("BlockAlignMismatch") &&
            item.includes("ByteRateMismatch"),
        )
      )
        fail(`${id}: invalid-layout decode_samples integration residual must be classified`);
    } else {
      if (!closeout.measured_infeasible?.some((item) => item.includes("f64 stereo 2 frame")))
        fail(`${id}: measured-infeasible f64 stereo 2 frame classification missing`);
      if (!closeout.proven_bounded_local?.some((item) => item.includes("fixed stereo round-trip")))
        fail(`${id}: proven bounded local round-trip classification missing`);
      if (property.required_assurance !== "Property Tested primary + selective Bounded Exhaustive")
        fail(`${id}: canonical required assurance vocabulary mismatch`);
    }
    const expectedUnproven = [
      ...(closeout.measured_infeasible ?? []).map((item) => `Measured-infeasible: ${item}`),
      ...(closeout.deferred ?? []).map((item) => `Deferred: ${item}`),
      ...(closeout.required_notrun ?? []).map((item) => `Required/NotRun: ${item}`),
    ];
    if (JSON.stringify(property.unproven_scope) !== JSON.stringify(expectedUnproven))
      fail(`${id}: unproven_scope does not match the closeout classification`);
    if (property.method_allocation?.deferred_scope !== closeout.deferred.join("、"))
      fail(
        `${id}: method_allocation.deferred_scope mixes non-deferred residuals or drifts from closeout`,
      );
    if (
      /measured-infeasible|600 s timeout|4\.6 GiB/.test(
        property.method_allocation?.deferred_scope ?? "",
      )
    )
      fail(`${id}: measured-infeasible evidence must not be classified as deferred`);
  }
  const publicPcmIds = [
    "WAV-PCM-CONV-007",
    "WAV-ROUNDTRIP-010",
    "MP4-PCM-EXTRACT-007",
    "AVI-PCM-005",
  ];
  const nanEvidence = "evidence/al274-nan-classification-integration";
  for (const id of publicPcmIds) {
    for (const [boundary, verdict] of [
      ["transparent same-format transfer", "NotRun"],
      ["precision conversion", "Pass"],
    ]) {
      if (
        !pcmRows.some(
          (row) =>
            row.boundary === boundary &&
            row.verdict === verdict &&
            row.property_ids.includes(id) &&
            row.evidence_path === `${nanEvidence}/verification.md`,
        )
      )
        fail(`${id}: missing Required/${verdict} for the public ${boundary} boundary`);
    }
  }
  const nativePcmLog = `${nanEvidence}/native.txt`;
  const nanTests = deterministic.filter(
    (d) => d.file === "crates/al-media/tests/pcm_nan_classification.rs",
  );
  if (
    nanTests.length !== 3 ||
    !exists(nativePcmLog) ||
    nanTests.some(
      (d) => d.verdict !== "Pass" || !read(nativePcmLog).includes(`test ${d.name} ... ok`),
    )
  )
    fail("expected three successful native PCM classification oracles");
  const aviPcm = matrix.properties?.find((p) => p.id === "AVI-PCM-005");
  if (
    aviPcm?.requirement_state !== "Required" ||
    aviPcm?.overall_verdict !== "local proof Pass / Property overall NotRun" ||
    !pcmRows.some(
      (row) =>
        row.boundary === "precision conversion" &&
        row.verdict === "NotRun" &&
        row.property_ids.includes("AVI-PCM-005"),
    )
  ) {
    fail("AVI-PCM-005 must retain Required/NotRun for general float and stream shapes");
  }
  if (!nanDesign || !exists(nanDesign.witness_path) || !exists(nanDesign.raw_path)) {
    fail("WAV NaN negative witness evidence is missing");
  } else {
    const witness = JSON.parse(read(nanDesign.witness_path));
    if (
      nanDesign.historical_bit_identity_verdict !== "Fail" ||
      nanDesign.verdict !== "NotRun" ||
      nanDesign.observed_bits?.join(" ") !== "0x7f800001 0x7ff8000020000000 0x7fc00001" ||
      witness.exit_code !== 101 ||
      witness.expected_failure_detected !== true ||
      !Object.values(witness.files ?? {}).every(
        (f) => f.byte_for_byte && f.before_sha256 === f.after_sha256,
      ) ||
      !read(nanDesign.raw_path).includes(
        "original=7f800001 decoded=7ff8000020000000 range=7ff8000020000000 reencoded=7fc00001",
      )
    )
      fail("WAV NaN witness must record actual native failure and byte-for-byte restoration");
  }
  if (!nanDesign?.kani_diagnosis_path || !exists(nanDesign.kani_diagnosis_path))
    fail("WAV NaN Kani semantics diagnosis evidence is missing");
  const extractDesign = matrix.boundary_designs?.["MP4-PCM-EXTRACT-007"];
  if (
    extract?.requirement_state !== "Required" ||
    extract?.overall_verdict !== "local proof Pass / Property overall NotRun" ||
    !pcmRows.some(
      (row) =>
        row.boundary === "transparent same-format transfer" &&
        row.verdict === "NotRun" &&
        row.property_ids.includes("MP4-PCM-EXTRACT-007"),
    ) ||
    extractDesign?.float_ordering?.rerun_group !== "mp4-pcm-decode" ||
    extractDesign?.connection_closure?.rerun_group !== "mp4-pcm-connection" ||
    !extractDesign?.connection_closure?.evidence_path ||
    !exists(extractDesign.connection_closure.evidence_path) ||
    !Array.isArray(extractDesign?.connection_assembly) ||
    extractDesign.connection_assembly.length !== 6 ||
    !extractDesign?.overall_verdict_note ||
    !extractDesign?.float_ordering?.evidence_path ||
    !exists(extractDesign.float_ordering.evidence_path) ||
    !extractDesign.evidence_path ||
    !exists(extractDesign.evidence_path)
  ) {
    fail("MP4-PCM-EXTRACT-007 design evidence or requirement/verdict mismatch");
  }
  const theorem = extractDesign?.arbitrary_length_theorem;
  const subboundaries = theorem?.subboundaries ?? [];
  const copyModel = subboundaries.find((row) => row.id === "C2 selected entry concatenation model");
  const tableMapModel = subboundaries.find((row) => row.id === "C1 table → map induction model");
  const callerLoopModel = subboundaries.find(
    (row) => row.id === "C1 spc=1 caller-loop result induction model",
  );
  const callerAdapter = subboundaries.find(
    (row) => row.id === "C1 spc=1 production caller adapter refinement",
  );
  const outerLoopSeam = subboundaries.find(
    (row) => row.id === "C1-PC-OL1a production outer-loop representative index seam",
  );
  const outerLoopSymbolic = subboundaries.find(
    (row) => row.id === "C1-PC-OL1b production outer-loop symbolic index seam",
  );
  const outerLoopSpc2 = subboundaries.find(
    (row) => row.id === "C1-PC-SPC2-OL1 spc=2 outer-loop seam composition",
  );
  const completedModels = [copyModel, tableMapModel, callerLoopModel];
  const [indexModel, ...pending] = subboundaries.filter(
    (row) =>
      !completedModels.includes(row) &&
      row !== callerAdapter &&
      row !== outerLoopSeam &&
      row !== outerLoopSymbolic &&
      row !== outerLoopSpc2,
  );
  if (
    !theorem?.evidence_path ||
    !exists(theorem.evidence_path) ||
    !theorem.verification_path ||
    !exists(theorem.verification_path) ||
    indexModel?.requirement_state !== "Required" ||
    indexModel?.verdict !== "Pass" ||
    indexModel?.assurance_kind !== "Theorem Proved" ||
    !indexModel.artifact_path ||
    !exists(indexModel.artifact_path) ||
    !indexModel.result_path ||
    !exists(indexModel.result_path) ||
    !/^C5 integer model: Pass\r?$/m.test(read(indexModel.result_path)) ||
    pending.length !== 3 ||
    !sameSet(
      pending.map((row) => row.id),
      [
        "C1 table → map production connection",
        "C2 selected entry concatenation",
        "C5 production refinement",
      ],
    ) ||
    pending.some((row) => row.requirement_state !== "Required" || row.verdict !== "NotRun")
  ) {
    fail("MP4-PCM-EXTRACT-007 arbitrary-length theorem subboundary mismatch");
  }
  if (
    outerLoopSeam?.requirement_state !== "Required" ||
    outerLoopSeam?.verdict !== "Pass" ||
    outerLoopSeam?.assurance_kind !== "Bounded Exhaustive" ||
    !outerLoopSeam.evidence_path ||
    !exists(outerLoopSeam.evidence_path) ||
    !outerLoopSeam.verification_path ||
    !exists(outerLoopSeam.verification_path) ||
    !outerLoopSeam.result_path ||
    !exists(outerLoopSeam.result_path) ||
    JSON.parse(read(outerLoopSeam.result_path)).verdict !== "pass" ||
    !/^[0-9a-f]{40}$/.test(outerLoopSeam.sync_commit ?? "") ||
    !outerLoopSeam.domain ||
    !outerLoopSeam.invariant ||
    !outerLoopSeam.residual ||
    !(outerLoopSeam.cost?.elapsed_s > 0) ||
    !(outerLoopSeam.cost?.max_rss_kib > 0)
  ) {
    fail("MP4-PCM-EXTRACT-007 C1-PC-OL1a outer-loop seam evidence mismatch");
  }
  if (
    outerLoopSymbolic?.requirement_state !== "Required" ||
    outerLoopSymbolic?.verdict !== "Pass" ||
    outerLoopSymbolic?.assurance_kind !== "Bounded Exhaustive" ||
    !outerLoopSymbolic.evidence_path ||
    !exists(outerLoopSymbolic.evidence_path) ||
    !outerLoopSymbolic.verification_path ||
    !exists(outerLoopSymbolic.verification_path) ||
    !outerLoopSymbolic.result_path ||
    !exists(outerLoopSymbolic.result_path) ||
    JSON.parse(read(outerLoopSymbolic.result_path)).verdict !== "pass" ||
    !/^[0-9a-f]{40}$/.test(outerLoopSymbolic.sync_commit ?? "") ||
    !outerLoopSymbolic.domain ||
    !outerLoopSymbolic.invariant ||
    !outerLoopSymbolic.residual ||
    !(outerLoopSymbolic.cost?.elapsed_s > 0) ||
    !(outerLoopSymbolic.cost?.max_rss_kib > 0)
  ) {
    fail("MP4-PCM-EXTRACT-007 C1-PC-OL1b symbolic index seam evidence mismatch");
  }
  if (
    outerLoopSpc2?.requirement_state !== "Required" ||
    outerLoopSpc2?.verdict !== "Pass" ||
    outerLoopSpc2?.assurance_kind !== "Bounded Exhaustive" ||
    !outerLoopSpc2.evidence_path ||
    !exists(outerLoopSpc2.evidence_path) ||
    !outerLoopSpc2.verification_path ||
    !exists(outerLoopSpc2.verification_path) ||
    !outerLoopSpc2.result_path ||
    !exists(outerLoopSpc2.result_path) ||
    JSON.parse(read(outerLoopSpc2.result_path)).verdict !== "pass" ||
    !/^[0-9a-f]{40}$/.test(outerLoopSpc2.sync_commit ?? "") ||
    !outerLoopSpc2.domain ||
    !outerLoopSpc2.invariant ||
    !outerLoopSpc2.residual ||
    !(outerLoopSpc2.cost?.elapsed_s > 0) ||
    !(outerLoopSpc2.cost?.max_rss_kib > 0)
  ) {
    fail("MP4-PCM-EXTRACT-007 C1-PC-SPC2-OL1 spc=2 outer-loop seam evidence mismatch");
  }
  if (
    callerAdapter?.requirement_state !== "Required" ||
    callerAdapter?.verdict !== "Pass" ||
    callerAdapter?.assurance_kind !== "Bounded Exhaustive" ||
    !callerAdapter.evidence_path ||
    !exists(callerAdapter.evidence_path) ||
    !callerAdapter.verification_path ||
    !exists(callerAdapter.verification_path) ||
    !callerAdapter.result_path ||
    !exists(callerAdapter.result_path) ||
    JSON.parse(read(callerAdapter.result_path)).verdict !== "pass" ||
    !/^[0-9a-f]{40}$/.test(callerAdapter.sync_commit ?? "") ||
    !callerAdapter.domain ||
    !callerAdapter.invariant ||
    !callerAdapter.residual ||
    !(callerAdapter.cost?.elapsed_s > 0) ||
    !(callerAdapter.cost?.max_rss_kib > 0)
  ) {
    fail("MP4-PCM-EXTRACT-007 C1 caller adapter evidence mismatch");
  }
  for (const [model, id, passPattern] of [
    [copyModel, "C2 selected-copy", /^C2 selected-copy model: Pass\r?$/m],
    [tableMapModel, "C1 table-map", /^C1 table-map model: Pass\r?$/m],
    [callerLoopModel, "C1 caller-loop induction", /^C1 caller-loop induction model: Pass\r?$/m],
  ]) {
    if (
      model?.requirement_state !== "Required" ||
      model?.verdict !== "Pass" ||
      model?.assurance_kind !== "Model" ||
      !model.artifact_path ||
      !exists(model.artifact_path) ||
      crypto.createHash("sha256").update(bytes(model.artifact_path)).digest("hex") !==
        model.artifact_sha256 ||
      !model.evidence_path ||
      !exists(model.evidence_path) ||
      !model.verification_path ||
      !exists(model.verification_path) ||
      !model.result_path ||
      !exists(model.result_path) ||
      !passPattern.test(read(model.result_path)) ||
      !/^[0-9a-f]{40}$/.test(model.sync_commit ?? "") ||
      !model.domain ||
      !model.invariant ||
      !model.residual ||
      !(model.cost?.elapsed_s > 0) ||
      !(model.cost?.max_rss_kib > 0)
    ) {
      fail(`MP4-PCM-EXTRACT-007 ${id} model evidence mismatch`);
    }
  }
  const table = matrix.properties?.find((p) => p.id === "MP4-TABLE-005");
  const tableDesign = matrix.boundary_designs?.["MP4-TABLE-005"];
  if (
    table?.requirement_state !== "Required" ||
    table?.overall_verdict !== "Pass" ||
    !/任意長|whole-call/.test(tableDesign?.overall_verdict_note ?? "") ||
    !/historical pre-refactor/.test(tableDesign?.overall_verdict_note ?? "") ||
    !/current fresh lane で 6\/6 Pass/.test(tableDesign?.overall_verdict_note ?? "") ||
    !/proof-cost decomposition/.test(tableDesign?.overall_verdict_note ?? "") ||
    !/bounded model \+ deterministic parser oracle \+ documented induction/.test(
      tableDesign?.overall_verdict_note ?? "",
    ) ||
    !Array.isArray(tableDesign?.connection_assembly) ||
    tableDesign.connection_assembly.length !== 3 ||
    !tableDesign?.required_member_set?.kani_proofs?.includes(
      "mp4_chunk_map_prefix_step_bounded_exact",
    ) ||
    tableDesign?.required_member_set?.deterministic_parser_oracle?.length !== 4 ||
    !tableDesign?.verification_path ||
    !exists(tableDesign.verification_path) ||
    !tableDesign?.overall_evidence_path ||
    !exists(tableDesign.overall_evidence_path)
  ) {
    fail("MP4-TABLE-005 design evidence or requirement/verdict mismatch");
  }
  const renderedMatrixPath = "target/formal/coverage-matrix.md";
  if (exists(renderedMatrixPath) && matrix.group_costs) {
    const rendered = read(renderedMatrixPath);
    if (rendered.includes("undefined")) fail("coverage-matrix.md renders undefined metadata");
    for (const [group, cost] of Object.entries(matrix.group_costs)) {
      if (cost?.verdict === "pass") continue;
      if (rendered.includes(`${group} Pass`))
        fail(
          `coverage-matrix.md renders ${group} as unqualified Pass although current fresh verdict is ${cost?.verdict}; historical/fresh separation required`,
        );
    }
  }
  const costDesign = matrix.cost_matrix_design;
  if (
    !costDesign?.evidence_path ||
    !exists(costDesign.evidence_path) ||
    costDesign.property_measurements?.status !== "measured" ||
    costDesign.assurance_pack_measurements?.status !== "measured" ||
    !costDesign.missing_reason
  ) {
    fail("cost matrix design evidence or measurement marker mismatch");
  }

  const costMatrix = matrix.cost_matrix;
  if (costMatrix?.schema !== "al274-cost-matrix/v1") {
    fail("coverage matrix lacks cost_matrix schema al274-cost-matrix/v1");
  } else {
    const extension = costMatrix.current_registry_extension;
    const pack = costMatrix.assurance_pack;
    const measuredMembers = pack?.selected_members ?? [];
    const measuredMemberSet = new Set(measuredMembers);
    const measuredOutsideRegistry = measuredMembers.filter((n) => !canonicalLocalNames.includes(n));
    if (measuredOutsideRegistry.length !== 0)
      fail(
        `controlled pack measurement contains members outside the current registry: ${measuredOutsideRegistry.join(",")}`,
      );
    const extensionNames = canonicalLocalNames.filter((n) => !measuredMemberSet.has(n));
    const measurementIsCurrent =
      extensionNames.length === 0 && measuredOutsideRegistry.length === 0;
    const groupOfHarness = new Map();
    for (const [group, members] of Object.entries(groups))
      for (const harness of members) groupOfHarness.set(harness, group);
    const extensionGroups = unique(
      extensionNames.map((n) => groupOfHarness.get(n)).filter(Boolean),
    );
    const expectedSelectiveEvidence = unique(
      extensionGroups.map((group) => matrix.group_costs?.[group]?.evidence_path).filter(Boolean),
    );
    if (measurementIsCurrent) {
      if (extension)
        fail(
          "current controlled pack measurement must not retain a registry-extension placeholder",
        );
    } else if (
      !extension ||
      !sameSet(extension.selected_members ?? [], extensionNames) ||
      extension.current_member_count !== canonicalLocalNames.length ||
      extension.controlled_pack_verdict !== "NotRun" ||
      extension.controlled_pack_elapsed_ms !== null ||
      !extension.reason ||
      !exists(extension.boundary_evidence ?? "") ||
      !sameSet(extension.selective_group_evidence ?? [], expectedSelectiveEvidence)
    )
      fail(
        "unmeasured current registry extensions must be explicit and must not be interpolated into the controlled pack",
      );
    const expectedMeasuredNames = canonicalLocalNames.filter((n) => measuredMemberSet.has(n));
    // 過去の controlled run は当時の集合で検査する。追加分を測定済みに補間しない。
    if (!pack) {
      fail("cost_matrix lacks assurance_pack aggregate");
    } else {
      if (pack.selection !== "assurance-pack") fail("assurance pack selection mismatch");
      if (!sameSet(pack.selected_members ?? [], expectedMeasuredNames)) {
        fail(
          `assurance pack aggregate member mismatch: aggregate-only=${diff(pack.selected_members ?? [], expectedMeasuredNames)} matrix-only=${diff(expectedMeasuredNames, pack.selected_members ?? [])}`,
        );
      }
      if ((pack.selected_members ?? []).length !== unique(pack.selected_members ?? []).length)
        fail("assurance pack aggregate contains duplicate selected members");
      if (pack.selected_member_count !== expectedMeasuredNames.length)
        fail(`assurance pack selected count mismatch: ${pack.selected_member_count}`);
      if (pack.distinct_member_count !== expectedMeasuredNames.length)
        fail(`assurance pack distinct count mismatch: ${pack.distinct_member_count}`);
      if (!Array.isArray(pack.missing_attempts) || !Array.isArray(pack.extra_attempts))
        fail("assurance pack missing/extra attempts are not arrays");
      if ((pack.extra_attempts ?? []).length !== 0)
        fail(`assurance pack extra attempts: ${(pack.extra_attempts ?? []).join(",")}`);
      if (typeof pack.lane_wall_time_ms !== "number" || pack.lane_wall_time_ms <= 0)
        fail("assurance pack lane wall time is not a positive measurement");
      if (pack.lane_process_tree_peak_rss_kb !== null || !pack.lane_process_tree_peak_rss_reason)
        fail("lane process-tree peak RSS must remain null with an explicit unmeasured reason");
      const breakdownTotal = Object.values(pack.verdict_breakdown ?? {}).reduce(
        (sum, n) => sum + (typeof n === "number" ? n : 0),
        0,
      );
      if (breakdownTotal !== expectedMeasuredNames.length)
        fail(`assurance pack verdict breakdown total mismatch: ${breakdownTotal}`);
      if (!pack.evidence_path || !exists(pack.evidence_path))
        fail(`assurance pack evidence missing: ${pack.evidence_path}`);
    }

    const propertyAggregates = costMatrix.property_aggregates ?? [];
    if (propertyAggregates.length !== 30)
      fail(`property aggregate count mismatch: ${propertyAggregates.length}`);
    for (const p of matrix.properties ?? []) {
      const aggregate = propertyAggregates.find((x) => x.unit_id === p.id);
      if (!aggregate) {
        fail(`missing property aggregate: ${p.id}`);
        continue;
      }
      const expectedMembers = rows
        .filter(
          (r) =>
            r.canonical_classification === "canonical local" &&
            r.property_ids.includes(p.id) &&
            measuredMemberSet.has(r.harness),
        )
        .map((r) => r.harness);
      if (!sameSet(aggregate.selected_members ?? [], expectedMembers))
        fail(
          `property aggregate member mismatch ${p.id}: aggregate-only=${diff(aggregate.selected_members ?? [], expectedMembers)} matrix-only=${diff(expectedMembers, aggregate.selected_members ?? [])}`,
        );
      if (
        (aggregate.selected_members ?? []).length !==
        unique(aggregate.selected_members ?? []).length
      )
        fail(`property aggregate contains duplicate members: ${p.id}`);
      if (
        !p.implemented_proofs.some((n) => extensionNames.includes(n)) &&
        aggregate.property_overall_verdict !== p.overall_verdict
      )
        fail(`property aggregate overall verdict drift: ${p.id}`);
      if (!aggregate.duplicate_accounting || !/dedupe/.test(aggregate.duplicate_accounting))
        fail(`property aggregate lacks dedupe rule: ${p.id}`);
    }

    const scenarios = costMatrix.rerun_scenarios ?? [];
    if (!Array.isArray(scenarios) || scenarios.length === 0)
      fail("cost_matrix lacks rerun scenarios");
    const copyScenario = scenarios.find(
      (s) => s.scenario_id === "rerun-mp4-extract-sample-bytes-v1",
    );
    if (!copyScenario) {
      fail("missing rerun-mp4-extract-sample-bytes-v1 scenario");
    } else {
      if (!sameSet(copyScenario.impacted_properties ?? [], ["MP4-PCM-EXTRACT-007"]))
        fail("rerun scenario impacted properties mismatch");
      if (!sameSet(copyScenario.selected_members ?? [], groups["mp4-pcm-stream-copy"] ?? []))
        fail("rerun scenario selected members mismatch");
      if (!copyScenario.selection_rule || !copyScenario.expected_cost_basis)
        fail("rerun scenario lacks selection rule or expected-cost basis");
      if (copyScenario.expected_cost?.lane_wall_time_ms !== null)
        fail("unexecuted rerun scenario lane wall time must remain null");
    }

    const comparisons = costMatrix.comparisons ?? [];
    const comparisonClass = new Map(comparisons.map((c) => [c.comparison_id, c]));
    for (const [id, expected] of [
      ["controlled-pack-vs-separate-group-sums", "partial"],
      ["new-local-vs-legacy-whole-call", "not-comparable"],
      ["controlled-members-vs-prior-group-members", "partial"],
    ]) {
      const row = comparisonClass.get(id);
      if (!row) fail(`missing comparison ${id}`);
      else if (row.classification !== expected || !row.reason)
        fail(`comparison ${id} classification mismatch: ${row.classification}`);
    }
    for (const row of comparisons) {
      if (!["comparable", "partial", "not-comparable"].includes(row.classification))
        fail(`unknown comparison classification: ${row.comparison_id}`);
    }

    if (!costMatrix.measurement_evidence || !exists(costMatrix.measurement_evidence)) {
      fail(`cost measurement evidence missing: ${costMatrix.measurement_evidence}`);
    } else {
      const evidence = JSON.parse(read(costMatrix.measurement_evidence));
      if (evidence.schema !== "al274-cost-matrix-completion/v1")
        fail(`cost measurement evidence schema mismatch: ${evidence.schema}`);
      if (evidence.run?.run_id !== costMatrix.run?.run_id)
        fail("cost measurement run_id does not match matrix aggregate");
      if (!Array.isArray(evidence.attempts)) fail("cost measurement attempts is not an array");
      if ((evidence.attempts ?? []).length !== pack?.recorded_attempt_count)
        fail("cost measurement attempt count does not match assurance pack aggregate");
      if (!evidence.aggregates?.assurance_pack || !Array.isArray(evidence.aggregates?.properties))
        fail("cost measurement lacks assurance-pack/property aggregates");
      for (const id of ["WAV-FMT-005", "WAV-WRITER-009"]) {
        const historical = evidence.aggregates?.properties?.find((p) => p.unit_id === id);
        const aggregate = propertyAggregates.find((p) => p.unit_id === id);
        if (
          !historical ||
          !sameSet(historical.selected_members ?? [], aggregate?.selected_members ?? []) ||
          historical.property_overall_verdict !== aggregate?.property_overall_verdict
        )
          fail(`${id}: historical cost snapshot was rewritten as current assurance`);
      }
    }
  }

  // 明示的な過剰保証の禁止: local Pass が dynamic/parser integration/public API no-panic を
  // 保証した形になっていないかを、語彙レベルで検査する。
  for (const row of rows.filter((r) => r.canonical_classification === "canonical local")) {
    const text = `${row.input_state_domain}\n${row.bound}\n${row.connection_conditions}`;
    if (
      /covers|proves|guarantees|証明する|保証する/.test(text) &&
      /public API whole|公開 API 全体|arbitrary length|任意長|parser integration/.test(text) &&
      !/除外|含まない|未証明|拡張しない|転用しない/.test(text)
    ) {
      fail(`${row.harness}: local proof wording may overclaim dynamic/parser/public-API coverage`);
    }
    const unproven = row.unproven_scope.join("\n");
    if (
      !/I\/O|allocation|diagnostic|公開 API 全体|parser integration|任意長|4\+|4 valid|dynamic/i.test(
        unproven,
      )
    ) {
      warn(`${row.harness}: unproven scope does not mention common dynamic/integration exclusions`);
    }
  }
}

if (warnings.length) {
  console.log("warnings:");
  for (const w of warnings) console.log(`  warning: ${w}`);
}
if (errors.length) {
  console.error(`validate-matrix: FAIL (${errors.length} error(s))`);
  for (const e of errors) console.error(`  error: ${e}`);
  process.exit(1);
}
console.log(
  `validate-matrix: PASS (registry + pinned inputs, no solver rerun) canonical=${matrix.counts?.canonical_harnesses} local=${matrix.counts?.canonical_local} legacy=${matrix.counts?.legacy_inventory} spike_excluded=${matrix.counts?.spike_excluded} proptest=${matrix.counts?.proptest} deterministic=${matrix.counts?.deterministic_regressions} properties=${matrix.counts?.properties}`,
);
