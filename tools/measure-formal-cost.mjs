// Issue #274 AC9: controlled assurance-pack cost measurement。
// `assurance-pack` alias で legacy inventory を除く canonical local proof を
// 1 回の Kani lane として実行し、Run/Attempt/Aggregate/Comparison を
// evidence 化する。proof harness・production code・ verdict は変更しない。
import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const MATRIX_PATH = "evidence/al274-kani-coverage-matrix/coverage-matrix.json";
const DEFAULT_OUT = "evidence/al274-cost-matrix-completion";
const ASSURANCE_PACK_GROUP = "assurance-pack";
const RUNNER_PATH = "tools/run-formal-kani.mjs";
const MEASURE_PATH = "tools/measure-formal-cost.mjs";
const DEFAULT_LANE_TIMEOUT_MS = 4 * 60 * 60 * 1000;

function usage() {
  return [
    "usage:",
    "  node tools/measure-formal-cost.mjs --print-plan",
    "  node tools/measure-formal-cost.mjs --execute [--out <dir>] [--run-id <id>]",
    "  node tools/measure-formal-cost.mjs --reaggregate [--out <dir>]",
    "",
    "--print-plan validates the assurance-pack measurement unit without running Kani.",
    "--reaggregate rebuilds Aggregate/Comparison from recorded attempts without running Kani.",
  ].join("\n");
}

function parseArgs(argv) {
  const args = {
    execute: false,
    printPlan: false,
    reaggregate: false,
    out: DEFAULT_OUT,
    runId: null,
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--execute") args.execute = true;
    else if (a === "--print-plan") args.printPlan = true;
    else if (a === "--reaggregate") args.reaggregate = true;
    else if (a === "--out") args.out = argv[++i];
    else if (a === "--run-id") args.runId = argv[++i];
    else if (a === "--help" || a === "-h") {
      console.log(usage());
      process.exit(0);
    } else {
      throw new Error(`unknown argument: ${a}\n${usage()}`);
    }
  }
  if (!args.execute && !args.printPlan && !args.reaggregate) args.printPlan = true;
  if ([args.execute, args.printPlan, args.reaggregate].filter(Boolean).length !== 1)
    throw new Error("--execute, --print-plan, and --reaggregate are mutually exclusive");
  return args;
}

function readJson(rel) {
  return JSON.parse(fs.readFileSync(path.join(REPO, rel), "utf8"));
}
function writeJson(file, value) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
}
function sha256File(rel) {
  return crypto
    .createHash("sha256")
    .update(fs.readFileSync(path.join(REPO, rel)))
    .digest("hex");
}
function unique(xs) {
  return [...new Set(xs)];
}
function sameSet(a, b) {
  const aa = unique(a);
  const bb = unique(b);
  return aa.length === bb.length && aa.every((x) => bb.includes(x));
}
function diff(a, b) {
  return unique(a).filter((x) => !b.includes(x));
}
function esc(s) {
  return String(s).replaceAll("|", "\\|").replaceAll("\n", "<br>");
}
function msToSeconds(ms) {
  return typeof ms === "number" ? `${(ms / 1000).toFixed(3)} s` : "unmeasured";
}

function parseRunner(runner) {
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
  const body = runner.match(/const HARNESS_GROUPS = \{([\s\S]*?)\n\};/)?.[1];
  if (!body) throw new Error("missing HARNESS_GROUPS");
  const groups = {};
  for (const m of body.matchAll(/"([^"]+)":\s*([A-Z0-9_]+)/g)) groups[m[1]] = arrayConst(m[2]);
  return {
    groups,
    registry: arrayConst("HARNESSES"),
    assurancePack: unique(Object.values(groups).flat()),
    hasAlias: runner.includes('const ASSURANCE_PACK_GROUP = "assurance-pack";'),
  };
}

function buildPlan() {
  const runner = fs.readFileSync(path.join(REPO, RUNNER_PATH), "utf8");
  const matrix = readJson(MATRIX_PATH);
  const parsed = parseRunner(runner);
  const localRows = matrix.harnesses.filter(
    (r) => r.canonical_classification === "canonical local",
  );
  const localHarnesses = localRows.map((r) => r.harness);
  const errors = [];
  if (!parsed.hasAlias) errors.push("runner lacks assurance-pack alias");
  if (!sameSet(parsed.assurancePack, localHarnesses)) {
    errors.push(
      `assurance-pack member mismatch: runner-only=${diff(parsed.assurancePack, localHarnesses).join(",")} matrix-only=${diff(localHarnesses, parsed.assurancePack).join(",")}`,
    );
  }
  const duplicate = parsed.assurancePack.length !== unique(parsed.assurancePack).length;
  if (duplicate) errors.push("assurance-pack member list contains duplicates");
  const groupsByHarness = new Map();
  for (const [group, members] of Object.entries(parsed.groups)) {
    for (const h of members) groupsByHarness.set(h, group);
  }
  return {
    schema: "al274-cost-matrix-plan/v1",
    assurance_pack_group: ASSURANCE_PACK_GROUP,
    groups: parsed.groups,
    selected_groups: Object.keys(parsed.groups),
    selected_members: parsed.assurancePack,
    selected_member_count: parsed.assurancePack.length,
    canonical_local_count: localHarnesses.length,
    legacy_inventory_excluded: matrix.harnesses
      .filter((r) => r.canonical_classification === "legacy inventory")
      .map((r) => r.harness),
    groups_by_harness: Object.fromEntries(groupsByHarness),
    matrix_path: MATRIX_PATH,
    runner_path: RUNNER_PATH,
    errors,
    matrix,
    localRows,
  };
}

function probe(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, {
    encoding: "utf8",
    timeout: opts.timeout ?? 30_000,
    cwd: opts.cwd ?? REPO,
    maxBuffer: 8 * 1024 * 1024,
  });
  return {
    status: r.status,
    stdout: r.stdout ?? "",
    stderr: r.stderr ?? "",
    error: r.error?.code ?? null,
    text: `${r.stdout ?? ""}${r.stderr ?? ""}`.trim(),
  };
}
function firstLine(s) {
  return (
    s
      .split(/\r?\n/)
      .find((line) => line.trim().length > 0)
      ?.trim() ?? null
  );
}
function wslDistros() {
  const r = spawnSync("wsl.exe", ["-l", "-q"], {
    encoding: "buffer",
    timeout: 30_000,
  });
  if (r.status !== 0 || !r.stdout) return [];
  return r.stdout
    .toString("utf16le")
    .split(/\r?\n/)
    .map((s) => s.replace(/[^\x20-\x7e]/g, "").trim())
    .filter((s) => s.length > 0 && s !== "docker-desktop");
}
function wslProbe(distro, script, timeout = 30_000) {
  return probe("wsl.exe", ["-d", distro, "--", "bash", "-lc", script], { timeout });
}
function detectKaniEnvironment() {
  const native = probe("cargo", ["kani", "--version"], { timeout: 30_000 });
  if (native.status === 0) return { kind: "native", distro: "native" };
  if (process.platform === "win32") {
    for (const distro of wslDistros()) {
      const kani = wslProbe(distro, "cargo kani --version");
      if (kani.status === 0) return { kind: "wsl", distro };
    }
    return { kind: "wsl", distro: null, missing_reason: "no WSL distro with working cargo kani" };
  }
  return { kind: "native", distro: null, missing_reason: "cargo kani is not installed" };
}
function envCommand(env, script) {
  if (env.kind === "wsl" && env.distro) return wslProbe(env.distro, script);
  return probe("bash", ["-lc", script]);
}
function collectEnvironment() {
  const kaniEnv = detectKaniEnvironment();
  const inKaniEnv = (script) => envCommand(kaniEnv, script);
  const rust = kaniEnv.distro ? inKaniEnv("rustc --version") : null;
  const cargo = kaniEnv.distro ? inKaniEnv("cargo --version") : null;
  const kani = kaniEnv.distro ? inKaniEnv("cargo kani --version") : null;
  const uname = kaniEnv.distro ? inKaniEnv("uname -a") : null;
  const osRelease = kaniEnv.distro
    ? inKaniEnv("cat /etc/os-release 2>/dev/null | head -n 8")
    : null;
  const cpu = kaniEnv.distro
    ? inKaniEnv(
        "printf 'model='; awk -F: '/model name/{sub(/^ /,\"\",$2); print $2; exit}' /proc/cpuinfo; printf 'nproc='; nproc; printf 'mem_kib='; awk '/MemTotal/{print $2}' /proc/meminfo",
      )
    : null;
  const mirrorTarget = kaniEnv.distro
    ? inKaniEnv(
        'if test -d "$HOME/.cache/al-formal-kani/src/target"; then echo present; find "$HOME/.cache/al-formal-kani/src/target" -mindepth 1 -maxdepth 1 2>/dev/null | wc -l; else echo absent; echo 0; fi',
      )
    : null;
  const kaniLines = (kani?.text ?? "")
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter(Boolean);
  const mirrorLines = (mirrorTarget?.text ?? "").split(/\r?\n/).map((s) => s.trim());
  return {
    host: {
      platform: process.platform,
      os_type: os.type(),
      os_release: os.release(),
      arch: process.arch,
      cpu_model: os.cpus()?.[0]?.model ?? null,
      logical_cpus: os.cpus()?.length ?? null,
      total_memory_kib: Math.round(os.totalmem() / 1024),
    },
    execution_environment: {
      kind: kaniEnv.kind,
      distro: kaniEnv.distro,
      missing_reason: kaniEnv.missing_reason ?? null,
      uname: firstLine(uname?.text ?? ""),
      os_release: osRelease?.text ?? null,
      cpu_model: cpu?.text.match(/model=([^\n]+)/)?.[1] ?? null,
      logical_cpus: Number(cpu?.text.match(/nproc=(\d+)/)?.[1] ?? 0) || null,
      total_memory_kib: Number(cpu?.text.match(/mem_kib=(\d+)/)?.[1] ?? 0) || null,
    },
    toolchain: {
      mise: firstLine(probe("mise", ["--version"]).text),
      node: process.version,
      rust: firstLine(rust?.text ?? ""),
      cargo: firstLine(cargo?.text ?? ""),
      kani:
        kaniLines.find((line) => line.includes("Kani Rust Verifier")) ??
        firstLine(kani?.text ?? ""),
      cbmc: kaniLines.find((line) => line.startsWith("CBMC")) ?? null,
    },
    cache: {
      dependency_build_cache: "unknown",
      reason:
        "runner recreates the WSL source mirror but preserves its target directory; whether cargo/solver artifacts are reused is not directly proven",
      wsl_mirror_target_present_before_run:
        mirrorLines[0] === "present" ? true : mirrorLines[0] === "absent" ? false : null,
      wsl_mirror_target_top_level_entries_before_run: Number(mirrorLines[1] ?? 0) || 0,
    },
  };
}

function gitInfo() {
  return {
    sha: firstLine(probe("git", ["rev-parse", "HEAD"]).text),
    branch: firstLine(probe("git", ["branch", "--show-current"]).text),
    dirty: probe("git", ["status", "--porcelain"]).text.length > 0,
    origin_main: firstLine(probe("git", ["rev-parse", "origin/main"]).text),
  };
}

function verdictOf(detail) {
  if (detail?.ok) return "Pass";
  if (detail?.bad) return "Fail";
  if (detail?.timedOut) return "Timeout";
  return "NotRun";
}
function failureClassification(verdict, detail) {
  if (verdict === "Pass") return null;
  if (verdict === "Timeout") return "Resource Limit / timeout";
  if (verdict === "Fail")
    return "verification failure; product defect and model error are not distinguished by the runner";
  return `incomplete execution; cause not determined (exit ${detail?.status ?? "missing"})`;
}
function addBreakdown(counts, verdict) {
  counts[verdict] = (counts[verdict] ?? 0) + 1;
}
function sumNumeric(values) {
  return values.every((v) => typeof v === "number") ? values.reduce((a, b) => a + b, 0) : null;
}
function maxNumeric(values) {
  const measured = values.filter((v) => typeof v === "number");
  return measured.length > 0 ? Math.max(...measured) : null;
}

function replaceManagedSection(file, marker, section) {
  const start = `<!-- ${marker}:start -->`;
  const end = `<!-- ${marker}:end -->`;
  const block = `${start}\n${section.trim()}\n${end}\n`;
  const current = fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "";
  const pattern = new RegExp(
    `${start.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}[\\s\\S]*?${end.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\n?`,
  );
  const next = pattern.test(current)
    ? current.replace(pattern, block)
    : `${current.trimEnd()}\n\n${block}`;
  fs.writeFileSync(file, next);
}

function aggregateCostMatrix({ plan, run, attempts, lane }) {
  const attemptByHarness = new Map();
  const duplicateAttemptMembers = [];
  for (const a of attempts) {
    if (attemptByHarness.has(a.member_id)) duplicateAttemptMembers.push(a.member_id);
    else attemptByHarness.set(a.member_id, a);
  }
  const expectedMembers = plan.localRows.map((r) => r.harness);
  const selectedMembers = plan.selected_members;
  const missingAttempts = expectedMembers.filter((h) => !attemptByHarness.has(h));
  const extraAttempts = attempts
    .map((a) => a.member_id)
    .filter((h) => !expectedMembers.includes(h));
  const selectedAttemptRows = selectedMembers.map((h) => attemptByHarness.get(h)).filter(Boolean);
  const breakdown = {};
  for (const a of selectedAttemptRows) addBreakdown(breakdown, a.verdict);
  for (const _h of missingAttempts) addBreakdown(breakdown, "Missing");
  const elapsedValues = selectedAttemptRows.map((a) => a.elapsed_ms);
  const rssValues = selectedAttemptRows.map((a) => a.max_rss_kb);
  const allPass =
    missingAttempts.length === 0 && selectedAttemptRows.every((a) => a.verdict === "Pass");
  const assurancePack = {
    unit_type: "assurance pack",
    unit_id: "required-local-kani-assurance-pack",
    run_id: run.run_id,
    selection: ASSURANCE_PACK_GROUP,
    selected_groups: plan.selected_groups,
    selected_members: selectedMembers,
    selected_member_count: selectedMembers.length,
    distinct_member_count: unique(selectedMembers).length,
    duplicate_member_ids: duplicateAttemptMembers,
    duplicate_accounting:
      "member_id（harness名）で dedupe し、同じ proof を pack 内で一度だけ数える",
    recorded_attempt_count: selectedAttemptRows.length,
    missing_attempts: missingAttempts,
    extra_attempts: extraAttempts,
    verdict_breakdown: breakdown,
    observed_attempt_elapsed_ms: missingAttempts.length === 0 ? sumNumeric(elapsedValues) : null,
    completed_proof_cost_ms: allPass ? sumNumeric(elapsedValues) : null,
    runner_reported_total_elapsed_ms: lane.runner_cost_summary?.total_elapsed_ms ?? null,
    lane_wall_time_ms: lane.wall_time_ms,
    max_observed_rss_kb: maxNumeric(rssValues),
    rss_measured_members: rssValues.filter((v) => typeof v === "number").length,
    rss_missing_members:
      rssValues.filter((v) => typeof v !== "number").length + missingAttempts.length,
    lane_process_tree_peak_rss_kb: null,
    lane_process_tree_peak_rss_reason:
      "unmeasured: /usr/bin/time -v は proof ごとの測定で、lane process tree 全体の peak ではない",
    evidence_path: run.evidence_path,
  };

  const propertyAggregates = plan.matrix.properties.map((p) => {
    const rows = plan.localRows.filter((r) => r.property_ids.includes(p.id));
    const memberIds = unique(rows.map((r) => r.harness));
    const memberAttempts = memberIds.map((h) => attemptByHarness.get(h)).filter(Boolean);
    const missing = memberIds.filter((h) => !attemptByHarness.has(h));
    const memberBreakdown = {};
    for (const a of memberAttempts) addBreakdown(memberBreakdown, a.verdict);
    for (const _h of missing) addBreakdown(memberBreakdown, "Missing");
    const memberElapsed = memberAttempts.map((a) => a.elapsed_ms);
    const memberRss = memberAttempts.map((a) => a.max_rss_kb);
    const propertyPass =
      missing.length === 0 &&
      memberIds.length > 0 &&
      memberAttempts.every((a) => a.verdict === "Pass");
    return {
      unit_type: "Property",
      unit_id: p.id,
      run_id: run.run_id,
      property_overall_verdict: p.overall_verdict,
      requirement_state: p.requirement_state,
      selected_members: memberIds,
      selected_member_count: memberIds.length,
      duplicate_accounting:
        "Property 内では member_id を dedupe する。複数 Property に跨る proof は各 Property の view に現れるが、pack aggregate では一度だけ数える",
      recorded_attempt_count: memberAttempts.length,
      missing_members: missing,
      verdict_breakdown: memberBreakdown,
      observed_attempt_elapsed_ms:
        memberIds.length > 0 && missing.length === 0 ? sumNumeric(memberElapsed) : null,
      completed_proof_cost_ms: propertyPass ? sumNumeric(memberElapsed) : null,
      max_observed_rss_kb: maxNumeric(memberRss),
      rss_measured_members: memberRss.filter((v) => typeof v === "number").length,
      rss_missing_members: memberRss.filter((v) => typeof v !== "number").length + missing.length,
      unmeasured_required_assurance:
        memberIds.length === 0
          ? "この controlled Kani lane に対応する canonical local proof はない。proptest/Deferred/未証明接続条件の cost はこの集計に含めない"
          : "接続条件・proptest・未証明領域の cost はこの Kani member aggregate に含めない",
      evidence_path: run.evidence_path,
    };
  });

  const scenarioMembers = plan.groups["mp4-pcm-stream-copy"] ?? [];
  const scenarioAttempts = scenarioMembers.map((h) => attemptByHarness.get(h)).filter(Boolean);
  const scenarioMissing = scenarioMembers.filter((h) => !attemptByHarness.has(h));
  const scenarioCost =
    scenarioMissing.length === 0 ? sumNumeric(scenarioAttempts.map((a) => a.elapsed_ms)) : null;
  const rerunScenarios = [
    {
      scenario_id: "rerun-mp4-extract-sample-bytes-v1",
      trigger_change: {
        production_subject: "crates/al-media/src/mp4.rs extract_sample_bytes",
        example_change: "sample byte range の選択・copy order・first-error semantics を変える変更",
      },
      impacted_properties: ["MP4-PCM-EXTRACT-007"],
      selection_rule:
        "production_subject が extract_sample_bytes の canonical local proof を選び、rerun_group mp4-pcm-stream-copy を実行する。append/prefix connection seam へ変更が及ぶ場合だけ mp4-pcm-connection を別 scenario として追加する",
      selected_members: scenarioMembers,
      selected_member_count: scenarioMembers.length,
      selected_groups: ["mp4-pcm-stream-copy"],
      duplicate_accounting:
        "scenario 内では member_id を dedupe する。現行の 2 member は重複しない",
      expected_cost_basis: `controlled run ${run.run_id} の measured attempt elapsed。timeout/abort があれば完了 cost にしない`,
      expected_cost: {
        observed_attempt_elapsed_ms: scenarioCost,
        completed_proof_cost_ms:
          scenarioMissing.length === 0 && scenarioAttempts.every((a) => a.verdict === "Pass")
            ? scenarioCost
            : null,
        max_observed_rss_kb: maxNumeric(scenarioAttempts.map((a) => a.max_rss_kb)),
        lane_wall_time_ms: null,
        lane_wall_time_reason:
          "unmeasured: この scenario はまだ選択再実行していない。controlled pack lane の wall time を按分しない",
      },
      missing_members: scenarioMissing,
      evidence_path: run.evidence_path,
    },
  ];

  const separateGroupSumMs = Object.values(plan.matrix.group_costs ?? {}).reduce(
    (sum, g) => sum + (typeof g.total_elapsed_ms === "number" ? g.total_elapsed_ms : 0),
    0,
  );
  const separateMaxRss = maxNumeric(
    Object.values(plan.matrix.group_costs ?? {}).map((g) => g.max_observed_rss_kb),
  );
  const separateGroupCount = Object.keys(plan.matrix.group_costs ?? {}).length;
  const comparisons = [
    {
      comparison_id: "controlled-pack-vs-separate-group-sums",
      older_or_baseline: `${separateGroupCount} separate group measurements recorded in coverage-matrix.group_costs`,
      newer_or_candidate: `controlled assurance-pack lane ${run.run_id}`,
      metrics: ["proof observed elapsed", "max observed RSS", "verdict breakdown"],
      guarantee_difference:
        "同等の canonical local proof population。ただし実行単位と cache 条件が違う",
      environment_difference:
        "別日・別 cache・group ごとの process 境界と、単一 controlled lane の差。測定環境は evidence に記録",
      classification: "partial",
      reason:
        "同じ proof populationと attempt cost を照合できるが、cache/build reuse と lane boundary が違うため lane wall time の厳密な新旧比較や速度比には使えない",
      observed_values: {
        separate_group_elapsed_sum_ms: separateGroupSumMs,
        separate_group_max_observed_rss_kb: separateMaxRss,
        controlled_pack_observed_attempt_elapsed_ms: assurancePack.observed_attempt_elapsed_ms,
        controlled_pack_lane_wall_time_ms: assurancePack.lane_wall_time_ms,
        controlled_pack_max_observed_rss_kb: assurancePack.max_observed_rss_kb,
      },
    },
    {
      comparison_id: "new-local-vs-legacy-whole-call",
      older_or_baseline:
        "legacy whole-call inventory (18 timeout/NotRun, detect_format_signature_rules only Pass)",
      newer_or_candidate: `controlled canonical local assurance pack ${run.run_id}`,
      metrics: ["completion time", "peak RSS", "guarantee scope"],
      guarantee_difference:
        "別。legacy は公開 API whole-call/round-trip、new は narrow local seam。公開 API 全体 no-panic へ転用しない",
      environment_difference:
        "legacy cap/timeout・進行中 RSS sample と、controlled lane の proof ごとの /usr/bin/time -v max RSS は同じ条件ではない",
      classification: "not-comparable",
      reason:
        "旧 proof の大半は完了していないため完了時間と完了時 peak RSS が存在しない。timeout/abort を完了時間に転記せず、速度比・メモリ削減率を保証同等の根拠にしない",
      observed_values: {
        legacy_completed_cost: null,
        controlled_pack_completed_cost_ms: assurancePack.completed_proof_cost_ms,
      },
    },
    {
      comparison_id: "controlled-members-vs-prior-group-members",
      older_or_baseline: "same harness attempts in prior per-group evidence",
      newer_or_candidate: `same harness attempts in controlled lane ${run.run_id}`,
      metrics: ["per-proof elapsed", "per-proof max RSS"],
      guarantee_difference:
        "同等の proof harness と oracle。production code はこの slice で変更していない",
      environment_difference: "runner SHA/cache/build reuse/source checkout が完全には同じではない",
      classification: "partial",
      reason:
        "member ごとの観測値は参照できるが、cache と checkout の差を除いた厳密な性能比較ではない。差分を速度改善・悪化の証拠にしない",
      observed_values: {
        member_count: selectedMembers.length,
      },
    },
  ];

  return {
    schema: "al274-cost-matrix/v1",
    generated_at: new Date().toISOString(),
    measurement_evidence: run.evidence_path,
    run,
    assurance_pack: assurancePack,
    property_aggregates: propertyAggregates,
    rerun_scenarios: rerunScenarios,
    comparisons,
    missing_measurements: [
      "lane process tree peak RSS は未計測。proof ごとの max RSS だけを記録する",
      "cache の dependency/build/solver reuse は unknown。mirror target の有無だけを記録する",
      "proptest/接続条件/Deferred/legacy whole-call は controlled Kani lane の集計対象外",
      "rerun scenario の lane wall time は未実施のため null",
    ],
  };
}

function measurementMarkdown(costMatrix) {
  const pack = costMatrix.assurance_pack;
  const rows = costMatrix.property_aggregates
    .map(
      (p) =>
        `| ${p.unit_id} | ${p.selected_member_count} | ${p.recorded_attempt_count} | ${esc(JSON.stringify(p.verdict_breakdown))} | ${msToSeconds(p.observed_attempt_elapsed_ms)} | ${p.max_observed_rss_kb ?? "unmeasured"} KiB | ${esc(p.property_overall_verdict)} |`,
    )
    .join("\n");
  return `# AL#274 controlled assurance-pack cost measurement\n\nRun: \`${costMatrix.run.run_id}\`。正本は [cost-measurement.json](cost-measurement.json) と coverage matrix の \`cost_matrix\` である。\n\n## Lane summary\n\n| item | value |\n| --- | --- |\n| selection | \`${pack.selection}\` |\n| members | ${pack.recorded_attempt_count}/${pack.selected_member_count} |\n| verdict breakdown | \`${JSON.stringify(pack.verdict_breakdown)}\` |\n| lane wall time | ${msToSeconds(pack.lane_wall_time_ms)} |\n| observed attempt elapsed | ${msToSeconds(pack.observed_attempt_elapsed_ms)} |\n| completed proof cost | ${msToSeconds(pack.completed_proof_cost_ms)} |\n| max observed proof RSS | ${pack.max_observed_rss_kb ?? "unmeasured"} KiB |\n| lane process-tree peak RSS | unmeasured |\n| cache | ${esc(costMatrix.run.cache.dependency_build_cache)} |\n\nlane process-tree peak RSS は未計測である。proof ごとの \`/usr/bin/time -v\` max RSS を lane 全体の peak へ転用しない。timeout/abort が発生した場合は observed attempt cost として残し、completed proof cost に入れない。\n\n## Property aggregate\n\n| Property | selected members | recorded attempts | verdict breakdown | observed elapsed | max RSS | Property overall verdict |\n| --- | ---: | ---: | --- | ---: | ---: | --- |\n${rows}\n\nProperty overall verdict は coverage matrix の値を写しただけであり、controlled lane の member Pass を Property Pass へ転用していない。proptest、接続条件、Deferred、未証明領域の cost はこの Kani aggregate に含めない。\n\n## Rerun scenario\n\n| scenario | impacted Property | members | expected observed elapsed | max RSS | 根拠 |\n| --- | --- | ---: | ---: | ---: | --- |\n| \`${costMatrix.rerun_scenarios[0].scenario_id}\` | ${costMatrix.rerun_scenarios[0].impacted_properties.join(", ")} | ${costMatrix.rerun_scenarios[0].selected_member_count ?? costMatrix.rerun_scenarios[0].selected_members.length} | ${msToSeconds(costMatrix.rerun_scenarios[0].expected_cost.observed_attempt_elapsed_ms)} | ${costMatrix.rerun_scenarios[0].expected_cost.max_observed_rss_kb ?? "unmeasured"} KiB | controlled lane の同 member 実測。lane wall は未実施なので null |\n\n## Comparison classification\n\n| comparison | classification | reason |\n| --- | --- | --- |\n${costMatrix.comparisons.map((c) => `| \`${c.comparison_id}\` | ${c.classification} | ${esc(c.reason)} |`).join("\n")}\n`;
}

function coverageMatrixSection(costMatrix) {
  const pack = costMatrix.assurance_pack;
  return `## Controlled assurance-pack measurement\n\nRun \`${costMatrix.run.run_id}\` は legacy inventory を除く canonical local proof ${pack.selected_member_count} 件を \`${pack.selection}\` alias で 1 lane 実行した記録である。詳細は [controlled measurement](../al274-cost-matrix-completion/cost-measurement.md) と [machine-readable evidence](../al274-cost-matrix-completion/cost-measurement.json) を参照。\n\n| metric | value |\n| --- | ---: |\n| recorded attempts | ${pack.recorded_attempt_count}/${pack.selected_member_count} |\n| verdict breakdown | \`${JSON.stringify(pack.verdict_breakdown)}\` |\n| lane wall time | ${msToSeconds(pack.lane_wall_time_ms)} |\n| observed attempt elapsed | ${msToSeconds(pack.observed_attempt_elapsed_ms)} |\n| completed proof cost | ${msToSeconds(pack.completed_proof_cost_ms)} |\n| max observed proof RSS | ${pack.max_observed_rss_kb ?? "unmeasured"} KiB |\n| lane process-tree peak RSS | unmeasured |\n\n重複計上の扱い: pack は member_id で dedupe する。Property aggregate は Property ごとの view なので、複数 Property に対応する proof は各 Property に現れる。Property 同士の elapsed を合計して全体 cost にしない。全体 cost は pack aggregate だけを使う。\n\n### Rerun scenarios\n\n| scenario | 変更対象 | impacted Property | selected members | expected observed elapsed | 未計測 |\n| --- | --- | --- | ---: | ---: | --- |\n${costMatrix.rerun_scenarios.map((s) => `| \`${s.scenario_id}\` | ${esc(s.trigger_change.production_subject)} | ${s.impacted_properties.join("<br>")} | ${s.selected_member_count ?? s.selected_members.length} | ${msToSeconds(s.expected_cost.observed_attempt_elapsed_ms)} | lane wall time は未実施 |`).join("\n")}\n`;
}

function costComparisonSection(costMatrix) {
  const comparisonRows = costMatrix.comparisons
    .map((c) => `| \`${c.comparison_id}\` | ${c.classification} | ${esc(c.reason)} |`)
    .join("\n");
  const pack = costMatrix.assurance_pack;
  return `## Controlled assurance-pack measurement\n\n| lane | verdict breakdown | proofs | lane wall | observed attempt elapsed | max proof RSS | comparability |\n| --- | --- | ---: | ---: | ---: | ---: | --- |\n| \`${costMatrix.run.run_id}\` | \`${JSON.stringify(pack.verdict_breakdown)}\` | ${pack.recorded_attempt_count}/${pack.selected_member_count} | ${msToSeconds(pack.lane_wall_time_ms)} | ${msToSeconds(pack.observed_attempt_elapsed_ms)} | ${pack.max_observed_rss_kb ?? "unmeasured"} KiB | pack内の同一条件集計。外部 lane との厳密比較は行わない |\n\ncontrolled lane の measured member cost は rerun scenario の予想 cost に使う。一方で lane process tree peak RSS は unmeasured、cache reuse は unknown、proptest/接続条件/legacy whole-call は lane 外である。\n\n### Updated comparison classification\n\n| comparison | classification | reason |\n| --- | --- | --- |\n${comparisonRows}\n\n厳密な旧新比較ができない理由は変わらない。旧 whole-call proof は大半が timeout/NotRun で完了時間と完了時 peak RSS がなく、保証範囲も公開 API whole-call と narrow local seam で異なる。timeout/abort を完了時間へ転記せず、速度比やメモリ削減率を保証同等の根拠にしない。\n`;
}

function writeMarkdownEvidence(outDir, costMatrix) {
  fs.writeFileSync(
    path.join(outDir, "cost-measurement.md"),
    `${measurementMarkdown(costMatrix)}\n`,
  );
  replaceManagedSection(
    path.join(REPO, "evidence/al274-kani-coverage-matrix/coverage-matrix.md"),
    "al274-cost-matrix-completion",
    coverageMatrixSection(costMatrix),
  );
  replaceManagedSection(
    path.join(REPO, "evidence/al274-kani-coverage-matrix/cost-comparison.md"),
    "al274-cost-matrix-completion",
    costComparisonSection(costMatrix),
  );
}

function updateCoverageMatrix(costMatrix) {
  const matrixFile = path.join(REPO, MATRIX_PATH);
  const matrix = JSON.parse(fs.readFileSync(matrixFile, "utf8"));
  matrix.cost_matrix = costMatrix;
  matrix.cost_matrix_design = {
    ...(matrix.cost_matrix_design ?? {}),
    evidence_path: "evidence/al274-kani-coverage-matrix/cost-matrix-design.md",
    comparability: ["comparable", "partial", "not-comparable"],
    property_measurements: {
      status: "measured",
      run_id: costMatrix.run.run_id,
      evidence_path: costMatrix.run.evidence_path,
      aggregate_count: costMatrix.property_aggregates.length,
      missing: costMatrix.missing_measurements,
    },
    assurance_pack_measurements: {
      status: "measured",
      run_id: costMatrix.run.run_id,
      evidence_path: costMatrix.run.evidence_path,
      selected_member_count: costMatrix.assurance_pack.selected_member_count,
      recorded_attempt_count: costMatrix.assurance_pack.recorded_attempt_count,
      verdict_breakdown: costMatrix.assurance_pack.verdict_breakdown,
      missing: costMatrix.missing_measurements,
    },
    missing_reason:
      "controlled Kani member/pack は実測済み。残る欠測は lane process tree peak RSS、cache reuse の確定、proptest/接続条件/legacy whole-call の同 lane cost、rerun scenario lane wall time",
  };
  fs.writeFileSync(matrixFile, `${JSON.stringify(matrix, null, 2)}\n`);
}

function executeMeasurement(args, plan) {
  if (plan.errors.length > 0)
    throw new Error(`invalid measurement plan: ${plan.errors.join("; ")}`);
  const outDir = path.resolve(REPO, args.out);
  const rawDir = path.join(outDir, "kani");
  fs.mkdirSync(rawDir, { recursive: true });
  const timestamp = new Date().toISOString().replace(/[:.]/g, "-");
  const runId = args.runId ?? `controlled-assurance-pack-${timestamp}`;
  const environment = collectEnvironment();
  const git = gitInfo();
  const laneTimeoutMs = Number(
    process.env.AL_COST_MEASUREMENT_TIMEOUT_MS ?? DEFAULT_LANE_TIMEOUT_MS,
  );
  const proofTimeoutMs = Number(process.env.AL_KANI_TIMEOUT_MS ?? 45 * 60 * 1000);
  const env = {
    ...process.env,
    AL_KANI_HARNESS_GROUP: ASSURANCE_PACK_GROUP,
    AL_KANI_LOG_DIR: rawDir,
  };
  delete env.AL_KANI_HARNESSES;

  const laneStartedIso = new Date().toISOString();
  const laneStarted = performance.now();
  const result = spawnSync("mise", ["run", "test-formal-kani"], {
    cwd: REPO,
    env,
    encoding: "utf8",
    timeout: laneTimeoutMs,
    maxBuffer: 64 * 1024 * 1024,
  });
  const laneEndedIso = new Date().toISOString();
  const wallTimeMs = Math.round(performance.now() - laneStarted);
  fs.writeFileSync(path.join(outDir, "lane-stdout.txt"), result.stdout ?? "");
  fs.writeFileSync(path.join(outDir, "lane-stderr.txt"), result.stderr ?? "");
  fs.writeFileSync(path.join(outDir, "lane-exitcode.txt"), `${result.status ?? "null"}\n`);

  const verdictPath = path.join(rawDir, "verdict.json");
  const runnerVerdict = fs.existsSync(verdictPath)
    ? JSON.parse(fs.readFileSync(verdictPath, "utf8"))
    : null;
  const details = runnerVerdict?.details ?? [];
  const rowByHarness = new Map(plan.localRows.map((r) => [r.harness, r]));
  const attempts = details.map((d, index) => {
    const row = rowByHarness.get(d.harness);
    const verdict = verdictOf(d);
    return {
      run_id: runId,
      member_id: d.harness,
      attempt_index: 1,
      proof_id: d.harness,
      property_ids: row?.property_ids ?? [],
      verification_target: row?.production_subject ?? null,
      assurance_kind: row?.assurance_kind ?? null,
      input_state_domain: row?.input_state_domain ?? null,
      bound: row?.bound ?? null,
      assume_stub: row?.assume_stub ?? null,
      requirement_state: row?.requirement_state ?? null,
      verdict,
      failure_classification: failureClassification(verdict, d),
      started_at: d.started_at ?? null,
      ended_at: d.ended_at ?? null,
      elapsed_ms: d.elapsed_ms ?? null,
      max_rss_kb: d.max_rss_kb ?? null,
      peak_memory_measurement: d.peak_memory_measurement ?? "unmeasured",
      timed_out: Boolean(d.timedOut),
      status: d.status ?? null,
      raw_result: d.ok
        ? "VERIFICATION:- SUCCESSFUL"
        : d.bad
          ? "VERIFICATION:- FAILED"
          : "incomplete",
      raw_evidence_path: path.join(args.out, "kani", `kani-${d.harness}.txt`).replaceAll("\\", "/"),
      runner_detail_index: index,
    };
  });
  const run = {
    run_id: runId,
    repo: "scarecrow173/audio-lens",
    sha: git.sha,
    branch: git.branch,
    git_dirty_at_measurement_start: git.dirty,
    baseline_origin_main: git.origin_main,
    dependency_lock: {
      path: "Cargo.lock",
      sha256: sha256File("Cargo.lock"),
    },
    runner_revision: {
      path: RUNNER_PATH,
      sha256: sha256File(RUNNER_PATH),
    },
    measurement_tool_revision: {
      path: MEASURE_PATH,
      sha256: sha256File(MEASURE_PATH),
    },
    command: "mise run measure-formal-cost",
    measured_child_command: "mise run test-formal-kani",
    group: ASSURANCE_PACK_GROUP,
    subset: null,
    selection_order: "HARNESS_GROUPS declaration order, flattened and deduplicated by harness name",
    lane: "controlled-assurance-pack",
    os: environment.host,
    execution_environment: environment.execution_environment,
    toolchain: environment.toolchain,
    profile: "cargo kani default",
    features: "al-media test harnesses with -Z stubbing; no additional feature selection",
    parallelism: 1,
    proof_timeout_ms: proofTimeoutMs,
    lane_timeout_ms: laneTimeoutMs,
    memory_limit: "none configured",
    cache: environment.cache,
    lane_started_at: laneStartedIso,
    lane_ended_at: laneEndedIso,
    lane_wall_time_ms: wallTimeMs,
    lane_exit_code: result.status,
    lane_timed_out: result.error?.code === "ETIMEDOUT",
    runner_verdict: runnerVerdict?.verdict ?? "missing",
    runner_reason: runnerVerdict?.reason ?? "runner verdict.json missing",
    evidence_path: `${args.out.replaceAll("\\", "/")}/cost-measurement.json`,
    stdout_path: `${args.out.replaceAll("\\", "/")}/lane-stdout.txt`,
    stderr_path: `${args.out.replaceAll("\\", "/")}/lane-stderr.txt`,
    exitcode_path: `${args.out.replaceAll("\\", "/")}/lane-exitcode.txt`,
  };
  const lane = {
    wall_time_ms: wallTimeMs,
    runner_cost_summary: runnerVerdict?.cost_summary ?? null,
  };
  const costMatrix = aggregateCostMatrix({ plan, run, attempts, lane });
  const evidence = {
    schema: "al274-cost-matrix-completion/v1",
    generated_at: new Date().toISOString(),
    run,
    attempts,
    aggregates: {
      assurance_pack: costMatrix.assurance_pack,
      properties: costMatrix.property_aggregates,
    },
    rerun_scenarios: costMatrix.rerun_scenarios,
    comparisons: costMatrix.comparisons,
    missing_measurements: costMatrix.missing_measurements,
    plan: {
      selected_groups: plan.selected_groups,
      selected_members: plan.selected_members,
      legacy_inventory_excluded: plan.legacy_inventory_excluded,
    },
  };
  writeJson(path.join(outDir, "cost-measurement.json"), evidence);
  writeMarkdownEvidence(outDir, costMatrix);
  updateCoverageMatrix(costMatrix);
  console.log(
    `measure-formal-cost: run=${runId} verdict=${run.runner_verdict} attempts=${attempts.length}/${plan.selected_member_count} lane_wall_ms=${wallTimeMs} exit=${result.status}`,
  );
  if (run.runner_verdict === "missing" || result.error) process.exitCode = 1;
}

function reaggregateEvidence(args, plan) {
  if (plan.errors.length > 0)
    throw new Error(`invalid measurement plan: ${plan.errors.join("; ")}`);
  const outDir = path.resolve(REPO, args.out);
  const evidencePath = path.join(outDir, "cost-measurement.json");
  if (!fs.existsSync(evidencePath))
    throw new Error(`measurement evidence missing: ${evidencePath}`);
  const evidence = JSON.parse(fs.readFileSync(evidencePath, "utf8"));
  if (evidence.schema !== "al274-cost-matrix-completion/v1")
    throw new Error(`measurement evidence schema mismatch: ${evidence.schema}`);
  const verdictPath = path.join(outDir, "kani", "verdict.json");
  const runnerVerdict = fs.existsSync(verdictPath)
    ? JSON.parse(fs.readFileSync(verdictPath, "utf8"))
    : null;
  const lane = {
    wall_time_ms: evidence.run?.lane_wall_time_ms,
    runner_cost_summary: runnerVerdict?.cost_summary ?? null,
  };
  const costMatrix = aggregateCostMatrix({
    plan,
    run: evidence.run,
    attempts: evidence.attempts ?? [],
    lane,
  });
  evidence.aggregates = {
    assurance_pack: costMatrix.assurance_pack,
    properties: costMatrix.property_aggregates,
  };
  evidence.rerun_scenarios = costMatrix.rerun_scenarios;
  evidence.comparisons = costMatrix.comparisons;
  evidence.missing_measurements = costMatrix.missing_measurements;
  evidence.plan = {
    selected_groups: plan.selected_groups,
    selected_members: plan.selected_members,
    legacy_inventory_excluded: plan.legacy_inventory_excluded,
  };
  evidence.reaggregation = {
    at: new Date().toISOString(),
    measurement_tool_revision: {
      path: MEASURE_PATH,
      sha256: sha256File(MEASURE_PATH),
    },
    note: "Kani was not rerun; Run and Attempt records are preserved while Aggregate/Comparison views were rebuilt",
  };
  writeJson(evidencePath, evidence);
  writeMarkdownEvidence(outDir, costMatrix);
  updateCoverageMatrix(costMatrix);
  console.log(
    `measure-formal-cost: reaggregated run=${evidence.run?.run_id} attempts=${(evidence.attempts ?? []).length}/${plan.selected_member_count}`,
  );
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const plan = buildPlan();
  if (args.printPlan) {
    const output = { ...plan, matrix: undefined, localRows: undefined };
    console.log(JSON.stringify(output, null, 2));
    if (plan.errors.length > 0) process.exitCode = 1;
    return;
  }
  if (args.reaggregate) {
    reaggregateEvidence(args, plan);
    return;
  }
  executeMeasurement(args, plan);
}

try {
  main();
} catch (e) {
  console.error(`measure-formal-cost: error: ${e.message}`);
  process.exit(1);
}
