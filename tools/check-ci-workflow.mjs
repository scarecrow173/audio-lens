// Issue #158 (安全な第一段階) ci.yml の Full CI 構造契約を fail-closed
// で検査する。actionlint の文法検査では担保できない「job 集合・
// needs・checkout 照合・選択実行機構の不在」を、YAML の indentation
// 構造に基づいて静的に照合する(ruviform-lock-rev.mjs と同じく
// 依存ゼロ・構造検査・任意の文字列 grep ではない)。
//
// - trigger: workflow_dispatch のみ(Issue #147/#158 最終段階で
//   pull_request/push を撤去。schedule/workflow_run 等他 trigger も
//   持たない)。手動 dispatch の inputs.expected_sha は省略可能。
// - Full CI は 3 OS の各 checkout で対象 SHA を照合する。
// - GPUI Linux は実 GUI 未測定を Jobs API に明示する。
// - 選択実行機構の残滓(impact job/classify-impact/
//   CI_IMPACT_SELECTIVE/期待集合 not_applicable/macos-summary)は
//   存在してはならない。
// - 未検証の workflow_dispatch inputs を run 本文へ展開しない。
//
// Usage:
//   node tools/check-ci-workflow.mjs            ci.yml を検査
//   node tools/check-ci-workflow.mjs <path>     任意ファイルを検査(負例 fixture 用)
// 成功時 exit 0 / 契約違反は全件列挙して exit 1。

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { GUI_NOT_RUN_STEP, HYGIENE_STEP } from "./ci/proof.mjs";

const WORKFLOW = resolve(".github/workflows/ci.yml");
const path = resolve(process.argv[2] ?? WORKFLOW);
const text = readFileSync(path, "utf8");
const lines = text.split("\n");

const failures = [];
function check(cond, msg) {
  if (!cond) failures.push(msg);
}

// --- indentation-aware structural helpers -------------------------------

// 0 インデントの top-level key ブロックを行配列で返す
// (例: topBlock("on") → `on:` 行の次の 0 indent までの行)。
function topBlock(key) {
  const start = lines.indexOf(`${key}:`);
  if (start === -1) return null;
  const out = [];
  for (let i = start + 1; i < lines.length; i++) {
    const l = lines[i];
    if (/^\S/.test(l)) break; // 次の top-level key
    out.push(l);
  }
  return out;
}

// `jobs:` 配下の job id(2 空白 indent)ごとの行ブロックを Map で返す。
function jobBlocks() {
  const jobs = topBlock("jobs");
  if (!jobs) return null;
  const map = new Map();
  let cur = null;
  for (const l of jobs) {
    const m = l.match(/^ {2}([A-Za-z0-9_-]+):\s*$/);
    if (m) {
      cur = m[1];
      map.set(cur, []);
    } else if (cur && /^ {2}\S/.test(l)) {
      cur = null; // 同階層の別 key(jobs ブロック末端の防御)
    } else if (cur) {
      map.get(cur).push(l);
    }
  }
  return map;
}

const blockText = (block) => block.join("\n");

// --- trigger / env 契約 ---------------------------------------------------

const on = topBlock("on");
check(!!on, "`on:` ブロックが存在しない");
if (on) {
  // trigger key は on: 直下の 2-indent key(inputs 等の nested key は
  // より深い indent のため拾われない)。
  const triggerKeys = on
    .map((l) => l.match(/^ {2}([A-Za-z_][A-Za-z0-9_]*):/))
    .filter(Boolean)
    .map((m) => m[1]);
  check(
    triggerKeys.length === 1 && triggerKeys[0] === "workflow_dispatch",
    `trigger が workflow_dispatch 唯一でない(actual: ${triggerKeys.join(", ")})`,
  );
  for (const bad of [
    "pull_request",
    "pull_request_target",
    "push",
    "schedule",
    "workflow_run",
    "issue_comment",
    "merge_group",
    "workflow_call",
  ]) {
    check(!triggerKeys.includes(bad), `禁止 trigger ${bad} が on: に存在する`);
  }
  // Read only the direct children of the expected_sha input, never a sibling's fields.
  const dispatch = on.indexOf("  workflow_dispatch:");
  const inputs = on.indexOf("    inputs:", dispatch + 1);
  const expected = on.indexOf("      expected_sha:", inputs + 1);
  const fields = [];
  for (let i = expected + 1; expected >= 0 && i < on.length; i++) {
    if (/^\s*(?:#.*)?$/.test(on[i])) continue;
    if (!/^ {8}\S/.test(on[i])) break;
    fields.push(on[i].trim());
  }
  check(
    dispatch >= 0 &&
      inputs > dispatch &&
      expected > inputs &&
      fields.includes("required: false") &&
      fields.includes("type: string") &&
      !fields.some((field) => field.startsWith("default:")),
    "workflow_dispatch.inputs.expected_sha must be an optional string with no default",
  );
}

const env = topBlock("env");
check(!!env, "`env:` ブロックが存在しない");
if (env) {
  check(
    !env.join("\n").includes("CI_IMPACT_SELECTIVE"),
    "env に CI_IMPACT_SELECTIVE が残っている(選択実行機構)",
  );
}

// --- 選択実行機構の残滓が全体に存在しないこと -------------------------------
// コメント内の言及(設計経緯の記録)は機構ではないため、各行から
// YAML コメント部を除いた実装部のみを検査対象にする。

const codeText = lines.map((l) => (/^\s*#/.test(l) ? "" : l.replace(/\s#.*$/, ""))).join("\n");

for (const token of [
  "classify-impact",
  "CI_IMPACT_SELECTIVE",
  "macos-summary",
  "not_applicable",
  "needs.impact",
  "steps.classify",
  "SHADOW",
]) {
  check(!codeText.includes(token), `workflow 内に選択実行機構の残滓 '${token}' が存在する`);
}

// --- 未検証入力の run 本文への式展開禁止 -----------------------------------
// 未検証入力を shell ソースへ埋め込まず、env 値として渡す。
// run: のブロック/インライン本文だけを抽出して検査する — env: 値や
// if: 式への入力式の使用は許可される境界であり違反ではない。
// ブロック内の行末 `#` 以降も GitHub 式展開は先に走るため、run 本文
// では行内コメントを除かない(全文を対象にする)。

const noFullCommentLines = lines.map((l) => (/^\s*#/.test(l) ? "" : l));

function runBodies() {
  const out = [];
  for (let i = 0; i < noFullCommentLines.length; i++) {
    const m = noFullCommentLines[i].match(/^(\s*)run:\s*(.*)$/);
    if (!m) continue;
    const indent = m[1].length;
    const inline = m[2].trim();
    if (inline.startsWith("|") || inline.startsWith(">")) {
      const body = [];
      for (let j = i + 1; j < noFullCommentLines.length; j++) {
        const l = noFullCommentLines[j];
        if (l.trim() && /^\s*/.exec(l)[0].length <= indent) break;
        body.push(l);
      }
      out.push(body.join("\n"));
    } else {
      out.push(inline);
    }
  }
  return out;
}

for (const body of runBodies()) {
  check(
    !/(?:github\.event\.inputs|\binputs)\./.test(body),
    "run 本文へ github.event.inputs.* を式展開している(未検証入力が shell コードとして解釈され得る。env 経由で値として渡すこと)",
  );
}

// --- job 集合契約 ----------------------------------------------------------

const jobs = jobBlocks();
check(!!jobs, "`jobs:` ブロックが解析できない");

const EXPECTED_JOBS = ["verify", "verify-macos"];
const checkoutStep = "Verify actual checkout SHA (v7)";
const commonPin = "a48f77b2d52321713454f1263595dcd716e7af11";
const depAccessPin = "a48f77b2d52321713454f1263595dcd716e7af11";
// Actions #17 fixes Bash 3.2 compatibility; all packed lanes use the same pin.
const toolchainPin = "a48f77b2d52321713454f1263595dcd716e7af11";
const platformLinux = "        if: " + "$" + "{{ runner.os == 'Linux' }}";
const stepHeader = (label) => `      - name: ${label}`;
function namedStep(block, name) {
  const label = stepHeader(name);
  const at = block.indexOf(label);
  if (at < 0 || block.filter((line) => line === label).length !== 1) return [];
  const end = block.findIndex((line, i) => i > at && line.startsWith("      - "));
  return block.slice(at + 1, end < 0 ? block.length : end).filter((line) => line.trim());
}
function inOrder(block, expected) {
  const indices = expected.map((label) => block.indexOf(stepHeader(label)));
  return indices[0] >= 0 && indices.every((item, i) => i === 0 || item > indices[i - 1]);
}

if (jobs) {
  check(
    jobs.size === EXPECTED_JOBS.length && EXPECTED_JOBS.every((name) => jobs.has(name)),
    "only packed verify and the separately observed macOS job may run",
  );
  const verify = jobs.get("verify") ?? [];
  const mac = jobs.get("verify-macos") ?? [];
  check(
    verify.includes("    name: verify ($" + "{{ matrix.os }})") &&
      verify.includes("    runs-on: $" + "{{ matrix.os }}") &&
      verify.includes("        os: [ubuntu-latest, windows-latest]") &&
      verify.includes("      fail-fast: false") &&
      !/^ {4}(?:if|continue-on-error|needs):/m.test(blockText(verify)),
    "required Linux and Windows verification cannot be skipped or masked",
  );
  check(
    verify.includes("    timeout-minutes: 25"),
    "Linux and Windows verification must time out after 25 minutes",
  );
  check(
    mac.includes("    name: verify-macos") &&
      mac.includes("    runs-on: macos-latest") &&
      mac.includes("    if: vars.CI_MACOS_DISABLED != '1'") &&
      mac.includes("    timeout-minutes: 60") &&
      mac.includes("    continue-on-error: true") &&
      !/^ {4}needs:/m.test(blockText(mac)),
    "macOS must run independently as the single exact observed leg",
  );
  for (const [lane, block] of jobs) {
    const actual = namedStep(block, checkoutStep).join("\n");
    const checkout = namedStep(block, "Checkout repository");
    const toolchain = namedStep(block, "Set up CI toolchain");
    const dependency = namedStep(block, "Configure locked Ruviform dependency access");
    const compiler = namedStep(block, "Start compiler cache");
    const packed = namedStep(block, "Run packed verification");
    check(
      checkout.includes("          ref: $" + "{{ github.sha }}") &&
        actual ===
          [
            "        uses: scarecrow173/actions/actions/verify-checkout@a48f77b2d52321713454f1263595dcd716e7af11",
            "        with:",
            "          event-sha: $" + "{{ github.sha }}",
            "          expected-sha: $" + "{{ inputs.expected_sha }}",
            "          expected-required: 'false'",
          ].join("\n") &&
        inOrder(block, ["Checkout repository", checkoutStep, "Set up CI toolchain"]),
      `${lane}: unconditional SHA proof must use exact checkout and locked proof inputs`,
    );
    check(
      toolchain.includes(
        `        uses: scarecrow173/actions/actions/setup-ci-toolchain@${toolchainPin}`,
      ) &&
        toolchain.includes("          cache_save: 'true'") &&
        dependency.includes(
          `        uses: scarecrow173/actions/actions/ruviform-dep-access@${depAccessPin}`,
        ) &&
        dependency.includes("          verify_lockfile: 'true'") &&
        dependency.includes(
          "          deploy_key: $" +
            "{{ github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && secrets.RUVIFORM_DEPLOY_KEY || '' }}",
        ) &&
        compiler.includes(
          `        uses: scarecrow173/actions/actions/compiler-cache@${commonPin}`,
        ) &&
        compiler.includes("          namespace: audiolens-v1-$" + "{{ runner.os }}") &&
        packed.join("\n") === "        uses: ./.github/actions/packed-verify" &&
        inOrder(block, [
          "Set up CI toolchain",
          "Configure locked Ruviform dependency access",
          "Start compiler cache",
          "Run packed verification",
        ]) &&
        block.filter((line) => /^ {8}continue-on-error:/.test(line)).length ===
          (lane === "verify" ? 2 : 0),
      `${lane}: packed verification, main-only storage and scoped access must be unconditional`,
    );
  }
  const hygiene = namedStep(verify, HYGIENE_STEP);
  const lfs = namedStep(verify, "Restore Linux LFS fixtures");
  check(
    [verify, mac].every((block) =>
      namedStep(block, "Checkout repository").includes(
        "          lfs: $" + "{{ runner.os != 'Linux' }}",
      ),
    ) &&
      !namedStep(verify, "Checkout repository").includes("          persist-credentials: false") &&
      inOrder(verify, [
        "Checkout repository",
        checkoutStep,
        "Set up CI toolchain",
        HYGIENE_STEP,
        "Restore Linux LFS fixtures",
        "Configure locked Ruviform dependency access",
        "Run packed verification",
      ]) &&
      hygiene.includes(platformLinux) &&
      lfs.includes(platformLinux) &&
      hygiene.includes("          prek run --all-files") &&
      hygiene.includes(
        "            git status --porcelain=v1 --untracked-files=all --ignored=matching",
      ) &&
      lfs.includes("          git lfs install --local") &&
      lfs.includes("          git lfs pull"),
    "Linux verify: full hygiene must pass before LFS hydration and the Rust lane",
  );
  check(
    namedStep(verify, "Install GPUI Linux build/runtime dependencies").join("\n") ===
      [
        "        if: runner.os == 'Linux'",
        "        uses: scarecrow173/actions/actions/setup-gpui-linux-deps@a48f77b2d52321713454f1263595dcd716e7af11",
        "        with:",
        "          profile: headless",
      ].join("\n") &&
      inOrder(verify, [
        "Install GPUI Linux build/runtime dependencies",
        "Run packed verification",
      ]) &&
      !mac.includes(stepHeader("Install GPUI Linux build/runtime dependencies")),
    "Linux GPUI: build plus headless packages must precede the packed verification",
  );
  check(
    namedStep(verify, GUI_NOT_RUN_STEP).join("\n") ===
      [
        "        if: always() && runner.os == 'Linux'",
        "        shell: bash",
        "        run: echo 'Real GUI (interactive desktop) = NotRun' >> \"$GITHUB_STEP_SUMMARY\"",
      ].join("\n") && !mac.includes(stepHeader(GUI_NOT_RUN_STEP)),
    "Linux GPUI: explicit NotRun marker is required",
  );
  const audit = "Record Rust build audit";
  const upload = "Upload Cargo timing report";
  const timingPolicy = [
    "        if: always() && matrix.os == 'ubuntu-latest'",
    "        continue-on-error: true",
  ];
  check(
    inOrder(verify, ["Run packed verification", GUI_NOT_RUN_STEP, audit, upload]) &&
      namedStep(verify, audit).join("\n") ===
        [
          ...timingPolicy,
          "        uses: scarecrow173/actions/actions/summarize-build-audit@a48f77b2d52321713454f1263595dcd716e7af11",
        ].join("\n") &&
      namedStep(verify, upload).join("\n") ===
        [
          ...timingPolicy,
          "        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02 # v4.6.2",
          "        with:",
          "          name: audio-lens-cargo-timings-attempt-$" + "{{ github.run_attempt }}",
          "          path: target/cargo-timings/cargo-timing-*.html",
          "          retention-days: 14",
          "          if-no-files-found: warn",
        ].join("\n"),
    "Linux Cargo timings must be summarized and uploaded after the GUI NotRun marker",
  );
}

if (path === WORKFLOW) {
  const source = readFileSync(resolve(".github/actions/packed-verify/action.yml"), "utf8");
  const ordered = [
    ["mise run verify-toolchain"],
    ["mise run check-formal-registry", "=="],
    ["cargo fetch --locked"],
    ["mise run check-ruviform-rev"],
    ["mise run check-ruviform-lock"],
    ["mise run fmt", "=="],
    ["mise run lint-full", "=="],
    ["mise run check-full", "!="],
    ["mise run build-full", "!="],
    ["mise run test-full $" + "{{ runner.os == 'Linux' && '--timings' || '' }}"],
    ["cargo build -p al-cli --profile ci"],
    ["mise run check-cli-headless"],
    ["mise run check-ui-gpui", "!="],
    ["mise run lint-ui-gpui", "=="],
    ["mise run test-ui-gpui"],
    ["mise run test-ui-gpui-real-headless"],
    ["mise run build-ui-gpui"],
  ];
  const actual = source
    .split(/\n {4}- name: /)
    .slice(1)
    .map((body) => {
      const lines = body.split("\n");
      const run = lines.filter((line) => line.startsWith("      run: "));
      const guard = lines.filter((line) => line.startsWith("      if: "));
      return [run.join("\n"), guard.join("\n")];
    });
  check(
    actual.length === ordered.length &&
      ordered.every(
        ([task, os], i) =>
          actual[i][0] === `      run: ${task}` &&
          actual[i][1] === (os ? `      if: runner.os ${os} 'Linux'` : ""),
      ),
    "packed verification must preserve every registry/workspace/CLI/GPUI command and its platform",
  );
  check(
    !/continue-on-error|jdx\/mise-action|mozilla-actions\/sccache-action|mise (trust|install)/.test(
      source,
    ),
    "packed verification may not hide failures or reinstall toolchain",
  );
  const lock = readFileSync(resolve("mise.ci.lock"), "utf8");
  check(
    ["linux-x64", "windows-x64", "macos-arm64"].every((os) =>
      lock.includes(`[tools.sccache."platforms.${os}"]`),
    ),
    "mise.ci.lock: sccache must be locked for each platform",
  );
}

if (failures.length) {
  console.error(`check-ci-workflow: ${failures.length} 件の契約違反 (${path})`);
  for (const f of failures) console.error(`  - ${f}`);
  process.exit(1);
}
console.log(`check-ci-workflow: Full CI 構造契約 OK (${path})`);
