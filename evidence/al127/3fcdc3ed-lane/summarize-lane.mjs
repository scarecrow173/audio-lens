import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const summaryPath = path.join(here, "summary.tsv");
const logDir = path.join(here, "logs");
const outPath = path.join(here, "lane-summary.json");

const lines = fs.readFileSync(summaryPath, "utf8").trim().split(/\r?\n/);
const entries = [];
for (const line of lines.slice(1)) {
  if (line.startsWith("canonical_lane_result=")) continue;
  const [ordinal, name, exit, seconds, log] = line.split("\t");
  const text = fs.readFileSync(path.join(logDir, log), "utf8");
  const cargoResults = [
    ...text.matchAll(/test result: [A-Za-z]+\. (\d+) passed; (\d+) failed; (\d+) ignored;/g),
  ].map((m) => ({
    passed: Number(m[1]),
    failed: Number(m[2]),
    ignored: Number(m[3]),
  }));
  const cargoTotals = cargoResults.reduce(
    (acc, row) => ({
      passed: acc.passed + row.passed,
      failed: acc.failed + row.failed,
      ignored: acc.ignored + row.ignored,
      suites: acc.suites + 1,
    }),
    { passed: 0, failed: 0, ignored: 0, suites: 0 },
  );
  const nodeTest = {};
  for (const key of ["tests", "suites", "pass", "fail", "cancelled", "skipped", "todo"]) {
    const matches = [...text.matchAll(new RegExp(`^ℹ ${key} (\\d+)$`, "gm"))];
    if (matches.length) nodeTest[key] = Number(matches.at(-1)[1]);
  }
  entries.push({
    ordinal: Number(ordinal),
    name,
    exit: Number(exit),
    seconds: Number(seconds),
    log: `logs/${log}`,
    cargoTotals,
    nodeTest,
  });
}

const environment = fs.existsSync(path.join(here, "environment.txt"))
  ? fs.readFileSync(path.join(here, "environment.txt"), "utf8")
  : "";

const resultLine =
  lines.find((line) => line.startsWith("canonical_lane_result=")) ??
  "canonical_lane_result=missing";
const output = {
  generated_at: new Date().toISOString(),
  resultLine,
  allExitZero: entries.length === 29 && entries.every((entry) => entry.exit === 0),
  entries,
  environment: Object.fromEntries(
    environment
      .split(/\r?\n/)
      .filter(Boolean)
      .map((line) => {
        const index = line.indexOf("=");
        return index === -1 ? [line, ""] : [line.slice(0, index), line.slice(index + 1)];
      }),
  ),
};
fs.writeFileSync(outPath, `${JSON.stringify(output, null, 2)}\n`);
console.log(`${outPath}: entries=${entries.length} allExitZero=${output.allExitZero}`);
