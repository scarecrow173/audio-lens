import fs from "node:fs";

const [input, output] = process.argv.slice(2);
if (!input || !output) {
  console.error("usage: node extract-bench-summary.mjs <bench-log> <out-json>");
  process.exit(2);
}
const records = [];
for (const line of fs.readFileSync(input, "utf8").split(/\r?\n/)) {
  if (!line.startsWith("{")) continue;
  try {
    records.push(JSON.parse(line));
  } catch {
    // cargo/mbx output can interleave non-JSON lines; only complete JSONL records are evidence.
  }
}
const run = records.find((r) => r.kind === "run") ?? null;
const refKernel = records.find((r) => r.kind === "ref_kernel") ?? null;
const cells = records
  .filter((r) => r.kind === "cell")
  .map((r) => {
    const base = {
      arm: r.arm,
      cell: r.cell,
      container: r.container,
      verdict: r.verdict,
      errors: r.errors,
      error_detail: r.error_detail,
      reasons: r.reasons,
      work: r.work,
    };
    if (r.arm === "kernel") {
      base.ratio = r.ratio;
      base.min_ratio = r.min_ratio;
      base.production_stats = r.b?.stats ?? null;
    } else {
      base.norm_ratio_e2e = r.norm_ratio_e2e;
      base.max_norm_ratio = r.max_norm_ratio;
      base.locate_norm_ratio = r.locate_norm_ratio;
      base.max_norm_ratio_locate = r.max_norm_ratio_locate;
      base.wall = r.wall;
      base.stage_walls_ns = r.stage_walls_ns;
      base.fingerprint = r.fingerprint;
    }
    return base;
  });
const gate = records.find((r) => r.kind === "gate") ?? null;
const summary = {
  schema: "al127.bench-frozen-summary/v1",
  source_log: input,
  run,
  ref_kernel: refKernel?.stats ?? null,
  cells,
  gate,
};
fs.writeFileSync(output, `${JSON.stringify(summary, null, 2)}\n`);
