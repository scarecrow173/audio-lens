// Check the unified tracker ingress, original evidence modes, and pinned CI implementation.
// Usage:
//   node tools/check-ci-tracker-workflows.mjs           repo root を検査
//   node tools/check-ci-tracker-workflows.mjs <root>    任意 root を検査(負例 fixture 用)
// 成功時 exit 0 / 契約違反は全件列挙して exit 1。

import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

// 共有実装の正本 pin。更新は全 workflow + この定数を同時に行う。
const SHARED_CI_REF = "eed590e0a3837e61c943d9de1d3efcfd7df32cb0";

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
  check(
    jobs?.size === 3 && jobs.has("track") && jobs.has("reconcile") && jobs.has("shadow"),
    `${TRACKER}: expected only track, reconcile, and read-only shadow jobs`,
  );
  for (const [name, guard] of [
    ["track", TRACK_GUARD],
    ["reconcile", RECONCILE_GUARD],
  ]) {
    const block = jobs?.get(name);
    if (!block) continue;
    const guards = block.filter((line) => /^ {4}if:/.test(line));
    check(
      guards.length === 1 && guards[0] === `    if: ${guard}`,
      `${TRACKER}: ${name} job guard mismatch`,
    );
    check(sharedCheckoutRef(block) === SHARED_CI_REF, `${TRACKER}: ${name} shared pin mismatch`);
    check(
      block.filter(
        (line) =>
          !line.trimStart().startsWith("#") && /\btools\/ci\/tracker\.mjs(?:\s|$)/.test(line),
      ).length === 1,
      `${TRACKER}: ${name} must invoke exactly one tracker`,
    );
  }
  const sb = blockText(jobs?.get("shadow"));
  check(
    sb.split("\n").filter((line) => /^ {4}if:/.test(line)).join("\n") ===
      "    if: github.event_name == 'workflow_run' || github.event_name == 'schedule' || (github.event_name == 'workflow_dispatch' && github.ref == format('refs/heads/{0}', github.event.repository.default_branch))",
    `${TRACKER}: shadow event guard mismatch`,
  );
  const shadowPermissions = sb.match(/^ {4}permissions:\s*\n((?: {6}[^\n]*\n?)*)/m)?.[1]?.trim();
  check(
    shadowPermissions === "contents: read\n      actions: read\n      issues: read",
    `${TRACKER}: shadow must have read-only permissions`,
  );
  check(
    sb.includes("uses: scarecrow173/actions/actions/track-ci@432815852aa98d11a309fec3c5b865344d033a71") &&
      sb.includes("dry-run: 'true'") &&
      sb.includes("ci-issue-tracker-shadow-report-attempt-") &&
      !sb.includes("secrets.") &&
      !sb.includes("tools/ci/tracker.mjs"),
    `${TRACKER}: shadow must use pinned shared tracker with dry-run and distinct artifact`,
  );

  const tb = jobs?.get("track");
  if (tb) {
    const tt = blockText(tb);
    const permissions = tt.match(/^ {4}permissions:\s*\n((?: {6}[^\n]*\n?)*)/m)?.[1]?.trim();
    check(
      permissions === "contents: read\n      actions: read\n      issues: write",
      `${TRACKER}: track permissions mismatch`,
    );
    // biome-ignore lint/suspicious/noTemplateCurlyInString: match a literal GitHub expression
    check(
      tt.includes("ref: ${{ github.sha }}"),
      `${TRACKER}: track checkout must use the default-branch workflow SHA`,
    );
    check(
      /^ {10}TRACKER_EVENT_PATH:\s*\$\{\{ github\.event_path \}\}$/m.test(tt),
      `${TRACKER}: event payload absent`,
    );
    check(
      !tt.includes("tools/ci/tracker.mjs --reconcile"),
      `${TRACKER}: track event uses reconciliation mode`,
    );
    check(
      (tt.match(/persist-credentials:\s*false/g) ?? []).length >= 2,
      `${TRACKER}: track checkout credentials must not persist`,
    );
  }
  const rb = jobs?.get("reconcile");
  if (rb) {
    const jt = blockText(rb);
    check(/^\s*timeout-minutes:\s*15\s*$/m.test(jt), `${TRACKER}: timeout-minutes: 15 が無い`);

    const perm = rb.join("\n").match(/^ {4}permissions:\s*\n((?: {6}[^\n]*\n?)*)/m);
    check(!!perm, `${TRACKER}: job permissions が無い`);
    if (perm) {
      const keys = [...perm[1].matchAll(/^ {6}([a-z_-]+):/gm)].map((m) => m[1]).sort();
      check(
        keys.length === 3 &&
          keys.includes("actions") &&
          keys.includes("contents") &&
          keys.includes("issues"),
        `${TRACKER}: job permissions が contents:read/actions:read/issues:write のみでない(actual: ${keys.join(", ")})`,
      );
      check(/ {6}contents:\s*read/.test(perm[1]), `${TRACKER}: contents: read が無い`);
      check(/ {6}actions:\s*read/.test(perm[1]), `${TRACKER}: actions: read が無い`);
      check(/ {6}issues:\s*write/.test(perm[1]), `${TRACKER}: issues: write が無い`);
    }

    check(
      // biome-ignore lint/suspicious/noTemplateCurlyInString: GitHub 式 ${...} をそのまま含む照合対象リテラル。template literal 化すると JS の式展開対象になり検査意味が壊れるため通常文字列を維持する
      jt.includes("ref: ${{ github.event.repository.default_branch || 'main' }}"),
      `${TRACKER}: 自 repo checkout が default branch 式 pin でない`,
    );
    check(
      // biome-ignore lint/suspicious/noTemplateCurlyInString: GitHub 式 ${...} をそのまま含む照合対象リテラル。template literal 化すると JS の式展開対象になり検査意味が壊れるため通常文字列を維持する
      jt.includes("ssh-key: ${{ secrets.RUVIFORM_DEPLOY_KEY }}"),
      `${TRACKER}: 共有 checkout が RUVIFORM_DEPLOY_KEY を使っていない`,
    );
    check(
      (jt.match(/persist-credentials:\s*false/g) ?? []).length >= 2,
      `${TRACKER}: 各 checkout の persist-credentials: false が不足`,
    );

    const selfIdx = rb.findIndex((l) => l.includes("node --test .ci-shared/ruviform/ci/tracker/"));
    const runIdx = rb.findIndex((l) => l.includes("tools/ci/tracker.mjs --reconcile"));
    check(runIdx !== -1, `${TRACKER}: tools/ci/tracker.mjs --reconcile 実行が無い`);
    check(
      selfIdx !== -1 && runIdx !== -1 && selfIdx < runIdx,
      `${TRACKER}: self-test(node --test ci/tracker)が実行 step より前に無い`,
    );
    check(
      runIdx !== -1 && rb[runIdx].includes("--report ci-issue-tracker-report.json"),
      `${TRACKER}: --report ci-issue-tracker-report.json が無い`,
    );
    check(
      rb.some((l) => /GH_TOKEN:\s*\$\{\{\s*secrets\.GITHUB_TOKEN\s*\}\}/.test(l)),
      `${TRACKER}: GH_TOKEN env が無い`,
    );
    check(
      jt.includes("actions/upload-artifact") && jt.includes("if: always()"),
      `${TRACKER}: if: always() の report upload が無い`,
    );
  }

  check(
    !rb?.some((line) => /^\s*TRACKER_EVENT_PATH\s*:/.test(line)),
    `${TRACKER}: reconciliation must not read an event payload`,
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
