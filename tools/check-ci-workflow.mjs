// Issue #158 (安全な第一段階) ci.yml の Full CI 構造契約を fail-closed
// で検査する。actionlint の文法検査では担保できない「job 集合・
// needs・checkout 照合・選択実行機構の不在」を、YAML の indentation
// 構造に基づいて静的に照合する(ruviform-lock-rev.mjs と同じく
// 依存ゼロ・構造検査・任意の文字列 grep ではない)。
//
// - trigger: workflow_dispatch のみ(Issue #147/#158 最終段階で
//   pull_request/push を撤去。schedule/workflow_run 等他 trigger も
//   持たない)。手動 dispatch の inputs.expected_sha は省略可能。
// - job 集合は固定: expected-sha, ruviform-access, hygiene,
//   verify, verify-macos, ui-verify, ui-verify-macos,
//   gpui-verify, gpui-verify-macos, gui-real。集約ジョブは追加しない。
// - lane jobs は needs: [ruviform-access, expected-sha] で
//   両 preflight の success を `if:` に課す(常時実行)。
// - expected-sha job は全 run で実 HEAD と github.sha を無条件照合し、
//   expected_sha が指定された場合はその値とも照合する
//   (github.event_name を参照する if: を持たない)。
// - 実際に checkout する各 job は Full CI SHA 証明 step を実行する。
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
import { CHECKOUT_STEP, GUI_NOT_RUN_STEP } from "./ci/proof.mjs";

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

// job ブロック内の `needs: [a, b]`(flow list 書法)を配列で返す。
function jobNeeds(block) {
  const m = block.join("\n").match(/^\s*needs:\s*\[([^\]]*)\]\s*$/m);
  if (!m) return null;
  return m[1]
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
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

const EXPECTED_JOBS = [
  "expected-sha",
  "ruviform-access",
  "hygiene",
  "verify",
  "verify-macos",
  "ui-verify",
  "ui-verify-macos",
  "gpui-verify",
  "gpui-verify-macos",
  "gui-real",
];

if (jobs) {
  const actual = [...jobs.keys()];
  check(
    actual.length === EXPECTED_JOBS.length && EXPECTED_JOBS.every((j) => actual.includes(j)),
    `job 集合が契約と一致しない(actual: ${actual.join(", ")})`,
  );

  // lane jobs: needs [ruviform-access, expected-sha] + success if:
  const LANES = [
    "verify",
    "verify-macos",
    "ui-verify",
    "ui-verify-macos",
    "gpui-verify",
    "gpui-verify-macos",
  ];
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
    const needs = jobNeeds(block);
    check(
      !!needs &&
        needs.length === 2 &&
        needs.includes("ruviform-access") &&
        needs.includes("expected-sha"),
      `job ${lane}: needs が [ruviform-access, expected-sha] でない(actual: ${needs ? needs.join(",") : "none"})`,
    );
    const ifLine = blockText(block).match(/^\s*if:\s*(.+)$/m);
    check(
      !!ifLine &&
        ifLine[1].includes("needs.ruviform-access.result == 'success'") &&
        ifLine[1].includes("needs.expected-sha.result == 'success'"),
      `job ${lane}: if: が両 preflight の success を要求していない`,
    );
  }

  // Jobs API が同じ名前を要求する。途中の gate や continue-on-error で証明を偽らない。
  for (const name of ["expected-sha", "hygiene", ...LANES]) {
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
        !/continue-on-error/.test(b),
      `job ${name}: exact checkout + unconditional SHA proof must precede validation`,
    );
  }

  // hygiene: expected-sha を needs(prek --all-files は既存維持)
  const hy = jobs.get("hygiene");
  if (hy) {
    const needs = jobNeeds(hy);
    check(
      !!needs && needs.length === 1 && needs[0] === "expected-sha",
      `job hygiene: needs が [expected-sha] でない(actual: ${needs ? needs.join(",") : "none"})`,
    );
    check(
      blockText(hy).includes("prek run --all-files"),
      "job hygiene: prek run --all-files step が無い",
    );
  }

  // gui-real: not_run 証跡の維持
  const gr = jobs.get("gui-real");
  if (gr) {
    check(
      blockText(gr).includes(`- name: ${GUI_NOT_RUN_STEP}`) &&
        blockText(gr).includes("status=not_run"),
      "job gui-real: not_run 証跡出力が無い",
    );
  }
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
  const sccacheVersion = (body) => {
    const setup = actionStep(body, "Set up sccache");
    const match = setup.match(/version:\s*["']v?(\d+)\.(\d+)\.(\d+)["']/);
    return match ? match.slice(1).map(Number) : null;
  };
  const minimumSccache = [0, 20, 1];

  for (const [file, lintLabel] of specs) {
    const body = readFileSync(resolve(file), "utf8");
    const lint = actionStep(body, lintLabel);
    check(
      lint.includes("if: inputs.os == 'ubuntu-latest'"),
      `${file}: Clippy must run only in the canonical Linux lane`,
    );

    const sccache = sccacheVersion(body);
    check(
      !!sccache && versionAtLeast(sccache, minimumSccache),
      `${file}: sccache must be v0.20.1 or newer so Windows rustc response-file spawns work`,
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
