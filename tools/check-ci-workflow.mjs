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
import { CHECKOUT_STEP, GUI_NOT_RUN_STEP, HYGIENE_STEP } from "./ci/proof.mjs";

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

const EXPECTED_JOBS = ["verify", "verify-macos", "gpui-verify", "gpui-verify-macos"];

if (jobs) {
  const actual = [...jobs.keys()];
  check(
    actual.length === EXPECTED_JOBS.length && EXPECTED_JOBS.every((j) => actual.includes(j)),
    `job 集合が契約と一致しない(actual: ${actual.join(", ")})`,
  );

  // Each lane owns its dependency transport; there is no selection job.
  const LANES = ["verify", "verify-macos", "gpui-verify", "gpui-verify-macos"];
  for (const lane of LANES) {
    const block = jobs.get(lane);
    if (!block) continue;
    const isMac = lane.endsWith("-macos");
    const job = blockText(block);
    const title = lane.replace(/-macos$/, "");
    const os = isMac ? "macos-latest" : `\${{ matrix.os }}`;
    check(
      job.includes(`name: ${title} (${os})`) &&
        job.includes(`runs-on: ${os}`) &&
        (isMac || /^ {8}os: \[ubuntu-latest, windows-latest\]$/m.test(job)),
      `job ${lane}: OS-L1 実行 OS または Jobs API 名が契約と一致しない`,
    );
    check(!/^ {4}(needs|if):/m.test(job), `job ${lane}: must run independently`);
    check(
      /^ {10}deploy_key: \$\{\{ secrets\.RUVIFORM_DEPLOY_KEY \}\}$/m.test(job) &&
        !job.includes("access_mode:"),
      `job ${lane}: pass the optional deploy key directly to the lane`,
    );
  }

  // Jobs API が同じ名前を要求する。途中の gate や continue-on-error で証明を偽らない。
  for (const name of LANES) {
    const block = jobs.get(name);
    if (!block) continue;
    const b = blockText(block);
    const proofHeader = `      - name: ${CHECKOUT_STEP}`;
    const proofIndex = block.indexOf(proofHeader);
    const stepBody = [];
    for (let i = proofIndex + 1; proofIndex >= 0 && /^ {8,}\S/.test(block[i] ?? ""); i++) {
      stepBody.push(block[i]);
    }
    check(
      proofIndex >= 0 &&
        block.filter((line) => line === proofHeader).length === 1 &&
        block.indexOf(`          ref: \${{ github.sha }}`) >= 0 &&
        block.indexOf(`          ref: \${{ github.sha }}`) < proofIndex &&
        stepBody.join("\n") ===
          [
            "        uses: scarecrow173/actions/actions/verify-checkout@5ba588fb775872704349a9bc9fa64fa353f0e487",
            "        with:",
            `          event-sha: \${{ github.sha }}`,
            `          expected-sha: \${{ inputs.expected_sha }}`,
            "          expected-required: 'false'",
          ].join("\n") &&
        !/continue-on-error/.test(b) &&
        block.slice(proofIndex + 1).find((line) => line.startsWith("      - name: ")) ===
          "      - name: Set up mise" &&
        block.filter((line) => line.includes("uses: jdx/mise-action@")).length === 1,
      `job ${name}: exact checkout + unconditional SHA proof must precede validation`,
    );
  }

  // Linux runs the full hygiene gate with LFS pointers before materializing fixtures or
  // entering the Rust composite. Windows/macOS continue checking out LFS objects directly.
  const verify = jobs.get("verify") ?? [];
  const verifyMac = jobs.get("verify-macos") ?? [];
  const stepHeader = (label) => `      - name: ${label}`;
  const stepIndex = (label) => verify.indexOf(stepHeader(label));
  const stepBody = (label) => {
    const start = stepIndex(label);
    const end = verify.findIndex((line, i) => i > start && line.startsWith("      - "));
    return verify.slice(start + 1, end < 0 ? verify.length : end);
  };
  const linuxOnly = "        if: " + "$" + "{{ matrix.os == 'ubuntu-latest' }}";
  const hygieneSteps = [HYGIENE_STEP, "Restore Linux LFS fixtures"];
  const order = [CHECKOUT_STEP, "Set up mise", ...hygieneSteps, "verify lane"].map(stepIndex);
  check(
    order[0] >= 0 &&
      order.every((index, i) => i === 0 || index > order[i - 1]) &&
      hygieneSteps.every(
        (label) =>
          verify.filter((line) => line === stepHeader(label)).length === 1 &&
          stepBody(label)
            .filter((line) => line.startsWith("        if:"))
            .join() === linuxOnly &&
          LANES.filter((lane) => lane !== "verify").every(
            (lane) => !(jobs.get(lane) ?? []).includes(stepHeader(label)),
          ),
      ) &&
      verify.includes("          lfs: " + "$" + "{{ matrix.os == 'windows-latest' }}") &&
      verifyMac.includes("          lfs: true") &&
      stepBody(HYGIENE_STEP).includes("          prek run --all-files") &&
      stepBody(HYGIENE_STEP).includes(
        "            git status --porcelain=v1 --untracked-files=all --ignored=matching",
      ) &&
      stepBody("Restore Linux LFS fixtures").includes("          git lfs pull"),
    "Linux verify: full hygiene must pass before LFS hydration and the Rust lane",
  );

  const gpui = blockText(jobs.get("gpui-verify") ?? []);
  const guiMarker = [
    `      - name: ${GUI_NOT_RUN_STEP}`,
    "        if: always() && matrix.os == 'ubuntu-latest'",
    "        run: echo 'Real GUI (interactive desktop) = NotRun' >> \"$GITHUB_STEP_SUMMARY\"",
  ].join("\n");
  check(gpui.includes(guiMarker), "Linux GPUI: explicit NotRun marker is required");
}

// --- CI/Composite Action の実行OS分担契約 ----------------------------
// 本番CIファイルの検査時のみ、参照先Composite ActionのLint/Native境界も照合。
// fixture pathを明示した負例テストは従来どおりci.yml単独を検査する。
if (path === WORKFLOW) {
  const actionStep = (src, label) => {
    const start = src.indexOf(`    - name: ${label}\n`);
    check(start >= 0, `composite step missing: ${label}`);
    if (start < 0) return "";
    const next = src.indexOf("\n    - name:", start + 1);
    return src.slice(start, next < 0 ? src.length : next);
  };

  const specs = [
    [".github/actions/verify/action.yml", "Lint workspace (Linux; mise run lint-full)"],
    [
      ".github/actions/gpui-verify/action.yml",
      "Lint GPUI feature (Linux-only; mise run lint-ui-gpui)",
    ],
  ];

  const versionAtLeast = (version, minimum) => {
    for (let i = 0; i < minimum.length; i++) {
      if (version[i] !== minimum[i]) return version[i] > minimum[i];
    }
    return true;
  };
  const sccacheLock = readFileSync(resolve("mise.ci.lock"), "utf8");
  const lockedVersion = sccacheLock.match(
    /\[\[tools\.sccache\]\]\nversion = "(\d+)\.(\d+)\.(\d+)"/,
  );
  check(
    lockedVersion !== null &&
      versionAtLeast(lockedVersion.slice(1).map(Number), [0, 20, 1]) &&
      ["linux-x64", "windows-x64", "macos-arm64"].every((platform) =>
        sccacheLock.includes(`[tools.sccache."platforms.${platform}"]`),
      ),
    "mise.ci.lock: Full CI requires sccache v0.20.1+ locked for Linux, Windows and macOS",
  );

  for (const [file, lintLabel] of specs) {
    const body = readFileSync(resolve(file), "utf8");
    // A failed configured key must never silently retry with anonymous HTTPS.
    const setup = actionStep(body, "Configure read-only access to private ruviform dependency");
    const keyed = actionStep(body, "Probe private ruviform access");
    const publicProbe = actionStep(body, "Probe anonymous ruviform access");
    const cleanup = actionStep(body, "Cleanup credential");
    const fetch = actionStep(body, "Fetch locked dependencies");
    check(
      setup.includes("if: inputs.deploy_key != ''") &&
        keyed.includes("if: inputs.deploy_key != ''") &&
        keyed.includes("run: git ls-remote git@github.com:scarecrow173/ruviform.git HEAD") &&
        publicProbe.includes("if: inputs.deploy_key == ''") &&
        publicProbe.includes(
          "run: git ls-remote https://github.com/scarecrow173/ruviform.git HEAD",
        ) &&
        cleanup.includes("if: always() && inputs.deploy_key != ''") &&
        fetch.includes("run: cargo fetch --locked") &&
        [setup, keyed, publicProbe].every((step) => body.indexOf(step) < body.indexOf(fetch)) &&
        ![setup, keyed, publicProbe, fetch].some((step) => step.includes("continue-on-error:")),
      `${file}: authenticated and anonymous probes must be exclusive, fail closed and precede a locked fetch`,
    );
    const lint = actionStep(body, lintLabel);
    check(
      lint.includes("if: inputs.os == 'ubuntu-latest'"),
      `${file}: Clippy must run only in the canonical Linux lane`,
    );

    check(
      !/jdx\/mise-action|mozilla-actions\/sccache-action|mise (trust|install)/.test(body),
      `${file}: the caller must own tool installation`,
    );

    if (file.includes("/verify/")) {
      const fmt = actionStep(body, "Check formatting (Linux canonical rustfmt)");
      check(fmt.includes("if: inputs.os == 'ubuntu-latest'"), "verify: rustfmt must be Linux-only");
      for (const [label, task] of [
        ["Type-check workspace (non-Linux; mise run check-full)", "check-full"],
        ["Build/link workspace (non-Linux; mise run build-full)", "build-full"],
      ]) {
        const step = actionStep(body, label);
        check(
          step.includes("if: inputs.os != 'ubuntu-latest'"),
          `verify: native ${task} missing outside Linux`,
        );
        check(step.includes(`run: mise run ${task}`), `verify: wrong ${task} command`);
      }
      check(body.includes("run: mise run test-full"), "verify: native test-full was removed");
      check(
        body.includes("cargo build -p al-cli --profile ci"),
        "verify: headless CLI Build/Link missing",
      );
    } else {
      check(
        body.includes("run: mise run check-ui-gpui"),
        `${file}: OS-specific type-check removed`,
      );
      check(body.includes("run: mise run test-ui-gpui"), `${file}: OS-specific test removed`);
      check(
        body.includes("run: mise run build-ui-gpui"),
        `${file}: native al-desktop Build/Link removed`,
      );
    }
  }
}

// --- 結果 -----------------------------------------------------------------

if (failures.length) {
  console.error(`check-ci-workflow: ${failures.length} 件の契約違反 (${path})`);
  for (const f of failures) console.error(`  - ${f}`);
  process.exit(1);
}
console.log(`check-ci-workflow: Full CI 構造契約 OK (${path})`);
