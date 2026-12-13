import fs from "node:fs";

const [pinnedPath, candidatePath, attributionPath, outJsonPath, outMdPath] = process.argv.slice(2);
if (!pinnedPath || !candidatePath || !attributionPath || !outJsonPath || !outMdPath) {
  console.error(
    "usage: node write-diff-classification.mjs <pinned-json> <candidate-json> <attribution-json> <out-json> <out-md>",
  );
  process.exit(2);
}
const pinned = JSON.parse(fs.readFileSync(pinnedPath, "utf8"));
const candidate = JSON.parse(fs.readFileSync(candidatePath, "utf8"));
const attribution = JSON.parse(fs.readFileSync(attributionPath, "utf8"));

const rows = [];
for (const cell of Object.keys(candidate.cells ?? {}).sort()) {
  if (!cell.startsWith("pipeline/")) continue;
  const a = pinned.cells?.[cell]?.fingerprint ?? {};
  const b = candidate.cells?.[cell]?.fingerprint ?? {};
  const names = [...new Set([...Object.keys(a), ...Object.keys(b)])].sort();
  const cellAttribution = attribution.cells?.[cell] ?? {};
  const exactPolicyReverseCheck =
    cellAttribution.actual_vs_candidate?.diff_count === 0 &&
    cellAttribution.rewritten_rev_and_policy_drift_vs_pinned?.diff_count === 0;
  for (const name of names) {
    if (JSON.stringify(a[name] ?? null) === JSON.stringify(b[name] ?? null)) continue;
    const jsonPaths = cellAttribution.rev_json_paths_by_file?.[name] ?? [];
    const isCheapFeatureRecord = name.startsWith("analysis/features/cheap/");
    const classification = !exactPolicyReverseCheck
      ? "behavioral-or-unexplained"
      : isCheapFeatureRecord
        ? "behavioral"
        : "stamp";
    rows.push({
      pin_name: `${cell}:${name}`,
      cell,
      artifact: name,
      frozen_value: a[name] ?? null,
      current_value: b[name] ?? null,
      classification,
      classification_detail: !exactPolicyReverseCheck
        ? "unexplained"
        : isCheapFeatureRecord
          ? "intentional additive feature rows from AL#388/PR #389 (input.valid_sample_count, input.nonfinite_missing_fraction, level.finite_sample_peak, level.finite_dc_offset, level.finite_rms_dbfs) plus provenance stamps"
          : "decoder/feature provenance stamp drift (ruviform rev and ruviform-audio-core crate stamp); no measurement, decision-path, lag, time-map, or artifact-structure diff after reverse normalization",
      judgment_basis: exactPolicyReverseCheck
        ? "snapshot artifact normalized hash matched candidate exactly; reversing the ruviform rev, the ruviform-audio-core stamp entry, and the five AL#388 additive feature rows matched the frozen baseline exactly"
        : "artifact hash reverse-check did not prove the known provenance/additive-row drift",
      rev_json_paths: jsonPaths,
    });
  }
}

const summary = {
  schema: "al127.fingerprint-diff-classification/v1",
  new_rev: attribution.new_rev ?? null,
  old_rev: attribution.old_rev ?? null,
  row_count: rows.length,
  stamp_rows: rows.filter((row) => row.classification === "stamp").length,
  behavioral_rows: rows.filter((row) => row.classification === "behavioral").length,
  behavioral_or_unexplained_rows: rows.filter((row) => row.classification !== "stamp").length,
  unexplained_rows: rows.filter((row) => row.classification === "behavioral-or-unexplained").length,
  rows,
};
fs.writeFileSync(outJsonPath, `${JSON.stringify(summary, null, 2)}\n`);

const lines = [
  "# fingerprint pin diff 分類表",
  "",
  `new rev: \`${summary.new_rev}\``,
  `old rev: \`${summary.old_rev}\``,
  "",
  "| pin name | frozen value | current value | 分類 | 分類内訳 | 判定根拠 | rev JSON paths |",
  "| --- | --- | --- | --- | --- | --- | --- |",
];
for (const row of rows) {
  lines.push(
    `| \`${row.pin_name}\` | \`${row.frozen_value}\` | \`${row.current_value}\` | ${row.classification} | ${row.classification_detail} | ${row.judgment_basis} | ${row.rev_json_paths.map((p) => `\`${p}\``).join("<br>")} |`,
  );
}
fs.writeFileSync(outMdPath, `${lines.join("\n")}\n`);
