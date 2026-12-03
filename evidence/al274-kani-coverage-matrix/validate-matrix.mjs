// AL#274 coverage matrix の fail-closed 検査。
// tools/run-formal-kani.mjs と formal test を read-only で解析し、matrix 側の
// unknown harness・漏れ・重複・spike 混入・evidence path 欠損を検出する。
import fs from "node:fs";
import path from "node:path";

const repo = process.cwd();
const matrixPath = "evidence/al274-kani-coverage-matrix/coverage-matrix.json";
const errors = [];
const warnings = [];
function fail(msg) {
  errors.push(msg);
}
function warn(msg) {
  warnings.push(msg);
}
function exists(p) {
  return fs.existsSync(path.join(repo, p));
}
function read(p) {
  return fs.readFileSync(path.join(repo, p), "utf8");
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
  if (runnerHarnesses.length !== 104)
    fail(`runner canonical harness count mismatch: ${runnerHarnesses.length}`);
  if (matrix.counts?.canonical_harnesses !== 104)
    fail(`matrix canonical count mismatch: ${matrix.counts?.canonical_harnesses}`);

  const classifications = rows.map((r) => r.canonical_classification);
  const countOf = (x) => classifications.filter((c) => c === x).length;
  if (countOf("canonical local") !== 85)
    fail(`canonical local count mismatch: ${countOf("canonical local")}`);
  if (countOf("legacy inventory") !== 19)
    fail(`legacy inventory count mismatch: ${countOf("legacy inventory")}`);
  if (matrix.counts?.canonical_local !== 85) fail("matrix.counts.canonical_local mismatch");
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
      if (row.verdict !== "Pass")
        fail(
          `${row.harness}: canonical local matrix verdict is not Pass (${row.verdict}); do not infer missing execution as Pass`,
        );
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
  if (matrixProptest.length !== 13) fail(`proptest count mismatch: ${matrixProptest.length}`);
  if (matrix.counts?.proptest !== 13) fail("matrix.counts.proptest mismatch");
  for (const p of matrix.proptest ?? []) {
    if (!exists(p.file)) fail(`proptest file missing: ${p.file}`);
    if (!read(p.file).includes(`fn ${p.name}`)) fail(`proptest not found in file: ${p.name}`);
    for (const id of p.property_ids ?? [])
      if (!propertyIds.has(id)) fail(`proptest ${p.name}: unknown property id ${id}`);
  }
  const deterministic = matrix.deterministic_regressions ?? [];
  if (deterministic.length !== 11)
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
    "wav-writer-float-encode",
    "mp4-pcm-float-conversion",
    "mp4-pcm-decode",
    "mp4-pcm-connection",
  ]) {
    const floatVerdictPath = matrix.group_costs?.[floatGroup]?.evidence_path;
    if (!floatVerdictPath || !exists(floatVerdictPath)) {
      fail(`${floatGroup}: missing canonical lane verdict`);
    } else {
      const lane = JSON.parse(read(floatVerdictPath));
      if (lane.verdict !== "pass") fail(`${floatGroup}: canonical lane is not pass`);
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
          fail(`${harness}: missing successful raw result or proof exceeded budget`);
        }
      }
    }
  }
  if (!Array.isArray(matrix.approval_required_decisions))
    fail("approval_required_decisions is not an array");

  const extract = matrix.properties?.find((p) => p.id === "MP4-PCM-EXTRACT-007");
  const extractDesign = matrix.boundary_designs?.["MP4-PCM-EXTRACT-007"];
  if (
    extract?.requirement_state !== "Required" ||
    extract?.overall_verdict !== "local proof Pass / Property overall NotRun" ||
    extractDesign?.f32_nan_bits !== "Accepted residual" ||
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
  const costDesign = matrix.cost_matrix_design;
  if (
    !costDesign?.evidence_path ||
    !exists(costDesign.evidence_path) ||
    costDesign.property_measurements !== null ||
    costDesign.assurance_pack_measurements !== null ||
    !costDesign.missing_reason
  ) {
    fail("cost matrix design evidence or missing-measurement marker mismatch");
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
  `validate-matrix: PASS canonical=${matrix.counts?.canonical_harnesses} local=${matrix.counts?.canonical_local} legacy=${matrix.counts?.legacy_inventory} spike_excluded=${matrix.counts?.spike_excluded} proptest=${matrix.counts?.proptest} deterministic=${matrix.counts?.deterministic_regressions} properties=${matrix.counts?.properties}`,
);
