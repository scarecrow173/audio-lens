// Verify the single shared CI issue writer and the independent Daily scheduler.
// Usage:
//   node tools/check-ci-tracker-workflows.mjs           repo root を検査
//   node tools/check-ci-tracker-workflows.mjs <root>    任意 root を検査(負例 fixture 用)
// 成功時 exit 0 / 契約違反は全件列挙して exit 1。

import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

// Daily still consumes the pinned Ruviform implementation.
const SHARED_CI_REF = "74c4afa35d13fb0a21bf938332543df175253df3";

const TRACK_CI = "scarecrow173/actions/actions/track-ci@5329c6c8ba7504f4b2f6ce01c34c67d065927859";

const ROOT = resolve(process.argv[2] ?? ".");
const WF = join(ROOT, ".github", "workflows");
const RETIRED = join(WF, "ci-issue-tracker-reconcile.yml");
const TRACKER = join(WF, "ci-issue-tracker.yml");
const DAILY = join(WF, "daily-ci.yml");
// biome-ignore lint/suspicious/noTemplateCurlyInString: GitHub 式 ${...} をそのまま含む照合対象リテラル。template literal 化すると JS の式展開対象になり検査意味が壊れるため通常文字列を維持する
const TRACKER_GROUP = "ci-issue-tracker-${{ github.repository }}";
const TRACK_GUARD = "github.event_name == 'workflow_run'";
const RECONCILE_GUARD =
  "github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == format('refs/heads/{0}', github.event.repository.default_branch))";

const failures = [];
function check(cond, msg) {
  if (!cond) failures.push(msg);
}

// --- indentation-aware structural helpers -------------------------------

function load(path) {
  if (!existsSync(path)) return null;
  const text = readFileSync(path, "utf8");
  return { path, text, lines: text.split("\n") };
}

// 0 インデントの top-level key ブロックを行配列で返す。
function topBlock(lines, key) {
  const start = lines.indexOf(`${key}:`);
  if (start === -1) return null;
  const out = [];
  for (let i = start + 1; i < lines.length; i++) {
    const l = lines[i];
    if (/^\S/.test(l)) break;
    out.push(l);
  }
  return out;
}

// `jobs:` 配下の job id(2 空白 indent)ごとの行ブロックを Map で返す。
function jobBlocks(lines) {
  const jobs = topBlock(lines, "jobs");
  if (!jobs) return null;
  const map = new Map();
  let cur = null;
  for (const l of jobs) {
    const m = l.match(/^ {2}([A-Za-z0-9_-]+):(?=\s|$)/);
    if (m) {
      cur = m[1];
      check(!map.has(cur), `duplicate job: ${cur}`);
      check(l.trimEnd().endsWith(":"), `inline job not allowed: ${cur}`);
      map.set(cur, []);
    } else if (/^ {2}[^\s#]/.test(l)) {
      check(false, `unsupported job declaration: ${l.trim()}`);
      cur = null;
    } else if (cur) {
      map.get(cur).push(l);
    }
  }
  return map;
}

const indentOf = (l) => (/^\s*/.exec(l)[0] || "").length;
const blockText = (block) => (block ? block.join("\n") : "");

// `with:` ブロック内で `repository: scarecrow173/ruviform` を持つ
// checkout の `ref:` 値を返す(見つからない場合 null)。repository 行と
// 同一 indent の ref: のみを拾い、block 外の ref は拾わない。
function sharedCheckoutRef(lines) {
  for (let i = 0; i < lines.length; i++) {
    const m = lines[i].match(/^(\s*)repository:\s*scarecrow173\/ruviform\s*$/);
    if (!m) continue;
    const indent = m[1].length;
    for (let j = i + 1; j < lines.length; j++) {
      const l = lines[j];
      if (!l.trim()) continue;
      if (indentOf(l) < indent) break; // with: ブロック終端
      const r = l.match(/^\s*ref:\s*(\S+)\s*$/);
      if (r && indentOf(l) === indent) return r[1];
    }
    return null;
  }
  return null;
}

// on: ブロック内の trigger 名(2 空白 indent の key)一覧。
function triggers(lines) {
  const on = topBlock(lines, "on");
  if (!on) return null;
  const out = [];
  for (const l of on) {
    const m = l.match(/^ {2}([A-Za-z_]+):/);
    if (m) out.push(m[1]);
  }
  return out;
}

// --- files ----------------------------------------------------------------

const tracker = load(TRACKER);
const day = load(DAILY);

check(!existsSync(RETIRED), `${RETIRED}: retired workflow still exists`);
check(!!tracker, `${TRACKER} が存在しない`);
check(!!day, `${DAILY} が存在しない`);

if (day) {
  const ref = sharedCheckoutRef(day.lines);
  check(ref === SHARED_CI_REF, `${DAILY}: shared pin mismatch`);
}

if (tracker) {
  const on = (topBlock(tracker.lines, "on") ?? []).filter(
    (line) => line.trim() && !line.trimStart().startsWith("#"),
  );
  const onContract = [
    "  workflow_run:",
    "    workflows: [ci]",
    "    types: [completed]",
    "    branches: [main]",
    "  schedule:",
    '    - cron: "23 */6 * * *"',
    "  workflow_dispatch:",
  ];
  check(
    on.join("\n") === onContract.join("\n"),
    `${TRACKER}: expected exactly main ci completion, original schedule, and manual dispatch`,
  );

  const concurrency = (topBlock(tracker.lines, "concurrency") ?? []).filter(
    (line) => line.trim() && !line.trimStart().startsWith("#"),
  );
  check(
    concurrency.join("\n") === `  group: ${TRACKER_GROUP}\n  cancel-in-progress: false`,
    `${TRACKER}: concurrency contract changed`,
  );
  check(/^permissions:\s*\{\}\s*$/m.test(tracker.text), `${TRACKER}: expected permissions: {}`);

  const jobs = jobBlocks(tracker.lines);
  check(jobs?.size === 1 && jobs.has("track"), `${TRACKER}: expected one tracker writer`);
  const block = jobs?.get("track") ?? [];
  const body = blockText(block.filter((line) => !line.trimStart().startsWith("#")));
  const guard = `${TRACK_GUARD} || ${RECONCILE_GUARD}`;
  check(
    block.filter((line) => /^ {4}if:/.test(line)).join("\n") === `    if: ${guard}`,
    `${TRACKER}: default-branch/manual or event guard changed`,
  );
  check(
    body.match(/^ {4}permissions:\n((?: {6}[^\n]*\n?)*)/m)?.[1]?.trim() ===
      "contents: read\n      actions: read\n      issues: write",
    `${TRACKER}: expected only contents:read, actions:read and issues:write`,
  );
  const uses = [...body.matchAll(/^ {8}uses: (\S+)(?:[ \t]+#.*)?$/gm)].map((m) => m[1]);
  check(
    uses.join("\n") ===
      [
        "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
        TRACK_CI,
        "actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02",
      ].join("\n"),
    `${TRACKER}: unexpected action, tracker pin, or extra writer`,
  );
  check(
    /^ {10}ref: \$\{\{ github\.sha \}\}$/m.test(body) &&
      /^ {10}persist-credentials: false$/m.test(body) &&
      !/secrets\.|tools\/ci\/tracker\.mjs/.test(body),
    `${TRACKER}: must read trusted configuration without persisted or cross-repo credentials`,
  );
  const input = (key, value) => body.split("\n").includes(`          ${key}: ${value}`);
  check(
    input("workflow-name", "ci") &&
      input("issue-subject", "Full CI") &&
      input("issue-label", "ci-failure") &&
      input("allowed-events", "workflow_dispatch,push") &&
      input("dry-run", "'false'") &&
      input("history-policy", `'{"frontier":"native-failure"}'`) &&
      /^ {10}profile: \$\{\{ steps\.config\.outputs\.profile \}\}$/m.test(body) &&
      body.includes("jq -ce . .github/ci/track-ci-profile.json"),
    `${TRACKER}: shared writer scope/profile/history-policy changed`,
  );
  check(
    /^ {4}timeout-minutes: 15$/m.test(body) &&
      body.includes(
        "github.event_name == 'workflow_run' && 'ci-issue-tracker-report' || 'ci-issue-tracker-reconcile-report'",
      ) &&
      body.includes("runner.temp }}/ci-issue-tracker-report.json") &&
      input("if-no-files-found", "error"),
    `${TRACKER}: timeout or historical report routing changed`,
  );
}

// --- daily-ci 入口維持 ------------------------------------------------------

if (day) {
  const tr = triggers(day.lines);
  if (tr) {
    check(tr.includes("schedule"), `${DAILY}: trigger schedule が無い`);
    check(tr.includes("workflow_dispatch"), `${DAILY}: trigger workflow_dispatch が無い`);
  }
}

// --- 結果 -----------------------------------------------------------------

if (failures.length) {
  console.error(`check-ci-tracker-workflows: ${failures.length} 件の契約違反 (${ROOT})`);
  for (const f of failures) console.error(`  - ${f}`);
  process.exit(1);
}
console.log(`check-ci-tracker-workflows: tracker workflow 構造契約 OK (${ROOT})`);
