// Issue #256 (D 層 formal verification): al-media WAV codec(第 1 標的)
// と MP4/AVI container parse(第 2 標的)の #[cfg(kani)] bounded proof
// harness(tests/formal_wav.rs・tests/formal_containers.rs と、
// WAV-RIFF-002/WAV-CHUNK-003/WAV-SCAN-004/WAV-RANGE-008 replacement、
// WAV-PCM-LAYOUT-006 scalar validation、WAV-PCM-CONV-007 integer/float conversion については
// src/wav.rs、MP4-BOX-002/MP4-SCAN-003/AVI-CHUNK-001/AVI-MOVI-003
// tag identity/movi entry composition/movi scan collection/stream kind
// classification/strh declaration/strh presence/strf declaration/strf capture/wb concatenation、
// MP4-TABLE-005 の stsc/chunk-map finite shape・time accumulation、
// MP4-PCM-DECL-006 の PCM declaration/capability、
// MP4-PCM-EXTRACT-007 scalar subboundary の sample byte range/integer conversion、
// MP4-PCM-EXTRACT-007 stream copy subboundary の bounded materialization/copy composition、
// MP4-PCM-EXTRACT-007 decode validation/ordering subboundary の validation composition/fixed small integer/float stream、
// AVI-TIME-004 の stream start tick、packet clock advance、
// stream clock state composition については src/mp4.rs/src/avi.rs、
// audio strf WAVEFORMATEX declaration については src/wav.rs、
// format signature detection については src/format.rs)を
// `cargo kani` で実行する lane runner。`mise run test-formal-kani`
// 経由で呼ぶ。
//
// Kani は Windows native では動かないため、実行環境を検出する:
//   1. native の `cargo kani`(Linux/macOS で provision 済みの場合)
//   2. Windows では WSL2 distro 内の `cargo kani`
// 環境・kani-verifier が provision されていない場合は verdict
// `not_run`(環境不在 — POLICIES §3、lane 失敗ではない)または
// `unsupported`(この platform では実行できない)を理由付きで出力して
// exit 0。実走して verification 結果が出れば `pass` -> exit 0、
// `fail` -> exit 1。
//
// Provision(honest not_run の案内と同じ手順):
//   wsl -d Ubuntu -- bash -lc "cargo install --locked kani-verifier && cargo kani setup"
//
// WSL 経路では /mnt 経由のビルド I/O を避けるため、cargo が必要とする
// source tree(Cargo.toml/Cargo.lock/.cargo/crates)を WSL native FS の
// mirror へ同期してから実行する。cargo の target-dir 設定・env 変数は
// 一切変更せず、build 出力は mirror 内の既定 ./target に収まる —
// Windows 側 repo の target/ には異 OS の artifact を書き込まない。
// mirror 更新では target/ だけを保持して source を再展開するため、
// dep build cache は再実行間で持続する。
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PACKAGE = "al-media";
const TIMEOUT_MS = Number(process.env.AL_KANI_TIMEOUT_MS ?? 45 * 60 * 1000);
const WSL_MIRROR = "$HOME/.cache/al-formal-kani/src";
// 証拠記録用: AL_KANI_LOG_DIR が指定された場合のみ、各 harness の
// raw 出力(stdout+stderr と終了メタ)を <dir>/kani-<harness>.txt に、
// 最終 JSON verdict を <dir>/verdict.json に書き出す。未指定では
// 何も書かない — env-detect・mirror・逐次実行・JSON verdict・
// fail-closed exit の意味論は不変。
const LOG_DIR = process.env.AL_KANI_LOG_DIR ? path.resolve(process.env.AL_KANI_LOG_DIR) : null;

function verdict(v, reason, extra = {}) {
  const rec = { lane: "test-formal-kani", verdict: v, reason, ...extra };
  const line = `${JSON.stringify(rec)}\n`;
  process.stdout.write(line);
  if (LOG_DIR) {
    fs.mkdirSync(LOG_DIR, { recursive: true });
    fs.writeFileSync(path.join(LOG_DIR, "verdict.json"), line);
  }
  process.exit(v === "fail" ? 1 : 0);
}

function probe(args, opts = {}) {
  const r = spawnSync(args[0], args.slice(1), {
    encoding: "utf8",
    timeout: 60_000,
    ...opts,
  });
  return { status: r.status, out: `${r.stdout ?? ""}${r.stderr ?? ""}` };
}

function nativeKani() {
  const r = probe(["cargo", "kani", "--version"]);
  return r.status === 0;
}

function wslDistros() {
  const r = spawnSync("wsl.exe", ["-l", "-q"], {
    encoding: "buffer",
    timeout: 30_000,
  });
  if (r.status !== 0 || !r.stdout) return [];
  // wsl.exe -l -q は UTF-16LE で出力する。
  return r.stdout
    .toString("utf16le")
    .split(/\r?\n/)
    .map((s) => s.replace(/[^\x20-\x7e]/g, "").trim())
    .filter((s) => s.length > 0 && s !== "docker-desktop");
}

function wslProbe(distro, script) {
  return probe(["wsl.exe", "-d", distro, "--", "bash", "-lc", script]);
}

function toWslPath(winPath) {
  const m = winPath.match(/^([A-Za-z]):[\\/](.*)$/);
  if (!m) return null;
  return `/mnt/${m[1].toLowerCase()}/${m[2].replace(/\\/g, "/")}`;
}

// --- env detect ------------------------------------------------------------

let distro = null;
if (nativeKani()) {
  distro = "native";
} else if (process.platform === "win32") {
  const distros = wslDistros();
  if (distros.length === 0) {
    verdict(
      "unsupported",
      "win32 host with no usable WSL2 distro (wsl.exe -l -q empty); " +
        "kani needs Linux/macOS — install WSL2 Ubuntu then provision " +
        "kani-verifier inside it",
    );
  }
  for (const d of distros) {
    const cargo = wslProbe(d, "command -v cargo");
    if (cargo.status !== 0) continue;
    const kani = wslProbe(d, "cargo kani --version");
    if (kani.status === 0) {
      distro = d;
      break;
    }
  }
  if (distro === null) {
    const seen = distros.join(", ");
    verdict(
      "not_run",
      `no WSL distro with working 'cargo kani' (distros seen: ${seen}); ` +
        "provision: wsl -d Ubuntu -- bash -lc " +
        "'cargo install --locked kani-verifier && cargo kani setup', " +
        "then re-run `mise run test-formal-kani`",
    );
  }
} else {
  verdict(
    "not_run",
    "'cargo kani' not installed on this host; provision: " +
      "cargo install --locked kani-verifier && cargo kani setup",
  );
}

// --- locate repo in the detected environment --------------------------------

let repoDir;
if (distro === "native") {
  repoDir = REPO;
} else {
  repoDir = toWslPath(REPO);
  if (repoDir === null) {
    verdict("unsupported", `repo path ${REPO} has no drive-letter mapping for WSL (/mnt/<drive>)`);
  }
  const ok = wslProbe(distro, `test -d '${repoDir}/crates/${PACKAGE}'`);
  if (ok.status !== 0) {
    verdict(
      "not_run",
      `repo not visible inside WSL ${distro} at ${repoDir} ` + `(Windows path: ${REPO})`,
    );
  }
}

// --- kani flag capability ----------------------------------------------------

const helpOut =
  distro === "native" ? probe(["cargo", "kani", "--help"]) : wslProbe(distro, "cargo kani --help");
// --tests: tests/ 内の harness を探索対象に含める。--harness:
// verification を filter 一致の harness に限る — 同じ
// formal_wav.rs の proptest #[test] を proof 対象として取り込まない
// ため、kani_proofs module 名で絞る。
const needFlags = ["--tests", "--harness"];
const missing = needFlags.filter((f) => !new RegExp(`(^|\\s)${f}(\\s|$)`, "m").test(helpOut.out));
if (missing.length > 0) {
  verdict(
    "not_run",
    `kani-verifier (env: ${distro}) lacks ${missing.join("/")}; ` +
      `harnesses live under ${PACKAGE}/tests/formal_wav.rs ` +
      `and ${PACKAGE}/tests/formal_containers.rs ` +
      "and cannot be reached",
  );
}

// --- run ---------------------------------------------------------------------
//
// Harnesses run SEQUENTIALLY, one `cargo kani` each: kani-driver does
// not flush per-harness results until the process exits, so a kill
// mid-run loses completed proofs. Per-harness runs keep every
// finished verdict. TIMEOUT_MS is the per-harness budget (env
// override: AL_KANI_TIMEOUT_MS). Keep this list in sync with the
// `mod kani_proofs` blocks in tests/formal_wav.rs and
// tests/formal_containers.rs, and the `mod proofs` blocks in src/wav.rs,
// src/mp4.rs, src/avi.rs, and src/format.rs.
const WAV_RIFF_HARNESSES = ["wav_riff_size_file_len_exact"];
const WAV_CHUNK_SCAN_HARNESSES = [
  "wav_chunk_boundary_step_exact",
  "wav_chunk_scan_progress_bounded_exact",
];
const WAV_RANGE_HARNESSES = [
  "wav_range_plan_valid_ranges_exact",
  "wav_range_plan_invalid_ranges_error",
];
const WAV_PCM_LAYOUT_HARNESSES = ["wav_pcm_layout_validation_exact"];
const WAV_FMT_HARNESSES = ["wav_fmt_chunk_role_exact", "wav_fmt_required_chunks_exact"];
const WAV_WRITER_STRUCTURE_HARNESSES = [
  "wav_writer_parameters_header_exact",
  "wav_writer_finish_sizes_exact",
];
const WAV_PCM_CONVERSION_HARNESSES = [
  "wav_pcm_integer_sample_width8_exact",
  "wav_pcm_integer_sample_width16_exact",
  "wav_pcm_integer_sample_width24_exact",
  "wav_pcm_integer_sample_width32_exact",
];
const WAV_PCM_FLOAT_CONVERSION_HARNESSES = [
  "wav_pcm_float32_sample_exact",
  "wav_pcm_float64_sample_exact",
];
const WAV_PCM_STREAM_ORDER_HARNESSES = [
  "wav_decode_samples_stream_order_width8_bounded_exact",
  "wav_decode_samples_stream_order_width16_bounded_exact",
  "wav_decode_samples_stream_order_width24_bounded_exact",
  "wav_decode_samples_stream_order_width32_bounded_exact",
  "wav_decode_samples_stream_order_float32_bounded_exact",
  "wav_decode_samples_stream_order_float64_bounded_exact",
];
const WAV_DECODE_SHAPE_ENUM_HARNESSES = [
  "wav_decode_samples_shape_width8_le3_bounded_exact",
  "wav_decode_samples_shape_width8_eq4_bounded_exact",
  "wav_decode_samples_shape_width16_le3_bounded_exact",
  "wav_decode_samples_shape_width16_eq4_bounded_exact",
  "wav_decode_samples_shape_width24_le3_bounded_exact",
  "wav_decode_samples_shape_width24_eq4_bounded_exact",
  "wav_decode_samples_shape_width32_le3_bounded_exact",
  "wav_decode_samples_shape_width32_eq4_bounded_exact",
  "wav_decode_samples_shape_float32_le3_bounded_exact",
  "wav_decode_samples_shape_float32_eq4_bounded_exact",
  "wav_decode_samples_shape_float64_le3_bounded_exact",
  "wav_decode_samples_shape_float64_eq4_bounded_exact",
  "wav_decode_samples_shape_fault_bounded_exact",
];
const WAV_DECODE_SHAPE_ENUM_WIDE_HARNESSES = [
  "wav_decode_samples_shape_wide_width8_bounded_exact",
  "wav_decode_samples_shape_wide_width16_bounded_exact",
  "wav_decode_samples_shape_wide_width24_bounded_exact",
  "wav_decode_samples_shape_wide_width32_bounded_exact",
  "wav_decode_samples_shape_wide_float32_bounded_exact",
  "wav_decode_samples_shape_wide_float64_bounded_exact",
];
const WAV_DECODE_SHAPE_ENUM_WIDER_HARNESSES = [
  "wav_decode_samples_shape_wider_width8_bounded_exact",
  "wav_decode_samples_shape_wider_width16_bounded_exact",
  "wav_decode_samples_shape_wider_width24_bounded_exact",
  "wav_decode_samples_shape_wider_width32_bounded_exact",
  "wav_decode_samples_shape_wider_float32_bounded_exact",
  "wav_decode_samples_shape_wider_float64_bounded_exact",
];
const WAV_DECODE_BOUNDED_LENGTH_HARNESSES = ["wav_decode_samples_len_reject_bounded_exact"];
const WAV_WRITER_INTEGER_ENCODE_HARNESSES = [
  "wav_writer_integer_sample_width16_exact",
  "wav_writer_integer_sample_width24_exact",
  "wav_writer_integer_sample_width32_exact",
];
const WAV_WRITER_FLOAT_ENCODE_HARNESSES = [
  "wav_writer_float32_sample_exact",
  "wav_writer_float64_sample_exact",
];
const WAV_WRITER_STREAM_ORDER_HARNESSES = [
  "wav_writer_stream_order_s16_bounded_exact",
  "wav_writer_stream_order_s24_bounded_exact",
  "wav_writer_stream_order_s32_bounded_exact",
  "wav_writer_stream_order_float32_bounded_exact",
  "wav_writer_stream_order_float64_bounded_exact",
];
const WAV_ROUNDTRIP_HARNESSES = [
  "wav_roundtrip_pcm_s16_bounded_exact",
  "wav_roundtrip_pcm_s24_bounded_exact",
  "wav_roundtrip_pcm_s32_bounded_exact",
  "wav_roundtrip_float32_bounded_exact",
  "wav_roundtrip_float64_bounded_exact",
];
const MP4_AVI_BOUNDARY_HARNESSES = ["mp4_box_header_step_exact", "avi_chunk_step_exact"];
const MP4_SCAN_HARNESSES = ["mp4_box_scan_progress_bounded_exact"];
const MP4_TABLE_CHUNK_MAP_HARNESSES = [
  "mp4_stsc_chunk_samples_len0_bounded_exact",
  "mp4_stsc_chunk_samples_len1_bounded_exact",
  "mp4_stsc_chunk_samples_len2_chunks0_bounded_exact",
  "mp4_stsc_chunk_samples_len2_chunks1_bounded_exact",
  "mp4_stsc_chunk_samples_len2_chunks2_bounded_exact",
  "mp4_stsc_chunk_samples_len2_chunks3_bounded_exact",
  "mp4_chunk_map_helper_spc1_len0_reject_bounded_exact",
  "mp4_chunk_map_helper_spc1_len1_bounded_exact",
  "mp4_chunk_map_helper_spc2_len1_reject_bounded_exact",
  "mp4_chunk_map_helper_spc2_len2_bounded_exact",
  "mp4_chunk_map_end_to_end_empty_bounded_exact",
  "mp4_chunk_map_end_to_end_single_sample_bounded_exact",
  "mp4_chunk_map_end_to_end_short_sizes_reject_bounded_exact",
  "mp4_chunk_map_end_to_end_overlong_sizes_reject_bounded_exact",
];
const MP4_TABLE_TIME_HARNESSES = [
  "mp4_stts_dts_series_finite_shape_exact",
  "mp4_ctts_cts_series_finite_shape_exact",
  "mp4_sample_table_pts_series_finite_shape_exact",
];
const MP4_TABLE_FINITE_SHAPE_HARNESSES = [
  "mp4_stsc_chunk_samples_len3_fixed_shape_exact",
  "mp4_chunk_map_helper_spc3_len3_bounded_exact",
  "mp4_chunk_map_helper_spc3_len4_bounded_exact",
  "mp4_chunk_map_helper_spc4_len3_reject_bounded_exact",
  "mp4_chunk_map_helper_spc4_len4_bounded_exact",
  "mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact",
];
const MP4_PCM_DECLARATION_HARNESSES = [
  "mp4_pcm_declaration_classification_exact",
  "mp4_pcm_capability_width_exact",
];
const MP4_PCM_TRACK_INCLUSION_HARNESSES = ["mp4_pcm_track_inclusion_bounded_exact"];
const MP4_PCM_FIRST_SELECTION_HARNESSES = ["mp4_first_pcm_selection_len2_bounded_exact"];
const MP4_PCM_FIRST_SELECTION_LEN3_HARNESSES = ["mp4_first_pcm_selection_len3_bounded_exact"];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN_HARNESSES = ["mp4_first_pcm_selection_bounded_len_exact"];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN6_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len6_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN8_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len8_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN12_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len12_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN16_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len16_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN18_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len18_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN19_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len19_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN20_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len20_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN21_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len21_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN22_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len22_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN23_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len23_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN24_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len24_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN25_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len25_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN26_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len26_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN27_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len27_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN28_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len28_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN29_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len29_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN30_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len30_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN31_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len31_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN32_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len32_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN33_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len33_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN34_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len34_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN35_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len35_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN36_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len36_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN37_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len37_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN38_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len38_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN39_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len39_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN40_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len40_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN41_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len41_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN42_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len42_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN43_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len43_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN44_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len44_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN45_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len45_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN46_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len46_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN47_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len47_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN48_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len48_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN49_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len49_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN50_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len50_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN51_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len51_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN52_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len52_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN53_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len53_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN54_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len54_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN55_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len55_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN56_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len56_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN57_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len57_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN58_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len58_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN59_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len59_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN60_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len60_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN61_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len61_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN62_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len62_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN63_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len63_tail_exact",
];
const MP4_PCM_FIRST_SELECTION_BOUNDED_LEN64_HARNESSES = [
  "mp4_first_pcm_selection_bounded_len64_tail_exact",
];
const MP4_PCM_CONNECTION_HARNESSES = [
  "mp4_chunk_map_prefix_step_bounded_exact",
  "mp4_extract_sample_bytes_prefix_step_bounded_exact",
  "mp4_decode_pcm_integer_prefix_step_width16_bounded_exact",
  "mp4_decode_pcm_float_prefix_step_width32_bounded_exact",
];
const MP4_C1_PRODUCTION_SEAM_HARNESSES = ["mp4_c1_append_chunk_model_refinement_bounded_exact"];
const MP4_C1_CHUNK_LOOP_HARNESSES = ["mp4_c1_two_chunk_append_composition_bounded_exact"];
const MP4_C1_SIZE_EXHAUSTION_HARNESSES = [
  "mp4_c1_second_chunk_missing_size_first_error_bounded_exact",
];
const MP4_C1_CALLER_LOOP_HARNESSES = [
  "mp4_c1_build_chunk_map_first_error_stop_bounded_exact",
  "mp4_c1_build_chunk_map_trailing_overlong_bounded_exact",
];
const MP4_C1_CALLER_SUCCESS_HARNESSES = [
  "mp4_c1_build_chunk_map_accepted_ordered_concat_bounded_exact",
];
const MP4_C1_ARBITRARY_CALLER_HARNESSES = ["mp4_c1_append_unit_step_arbitrary_prefix_exact"];
const MP4_C1_CALLER_ADAPTER_HARNESSES = [
  "mp4_c1_caller_adapter_step_arbitrary_prefix_exact",
  "mp4_c1_caller_adapter_terminal_contract_bounded_exact",
];
const MP4_C1_SPC2_OUTER_SEAM_HARNESSES = [
  "mp4_c1_spc2_outer_seam_pos0_bounded_exact",
  "mp4_c1_spc2_outer_seam_pos1_bounded_exact",
  "mp4_c1_spc2_outer_seam_pos2_bounded_exact",
  "mp4_c1_spc2_outer_seam_pos3_bounded_exact",
];
const MP4_PCM_EXTRACTION_HARNESSES = [
  "mp4_sample_byte_range_exact",
  "mp4_pcm_integer_sample_width8_exact",
  "mp4_pcm_integer_sample_width16_exact",
  "mp4_pcm_integer_sample_width24_exact",
  "mp4_pcm_integer_sample_width32_exact",
];
const MP4_PCM_STREAM_COPY_HARNESSES = [
  "mp4_extract_sample_bytes_copy_order_bounded_exact",
  "mp4_extract_sample_bytes_first_error_bounded_exact",
];
const MP4_PCM_DECODE_HARNESSES = [
  "mp4_decode_pcm_validation_bounded_exact",
  "mp4_decode_pcm_integer_stream_order_width8_bounded_exact",
  "mp4_decode_pcm_integer_stream_order_width16_bounded_exact",
  "mp4_decode_pcm_integer_stream_order_width24_bounded_exact",
  "mp4_decode_pcm_integer_stream_order_width32_bounded_exact",
  "mp4_decode_pcm_float_stream_order_width32_bounded_exact",
  "mp4_decode_pcm_float_stream_order_width64_bounded_exact",
];
const MP4_PCM_DECODE_SHAPE_ENUM_HARNESSES = [
  "mp4_decode_pcm_integer_shape_le3_width8_bounded_exact",
  "mp4_decode_pcm_integer_shape_le3_width16_bounded_exact",
  "mp4_decode_pcm_integer_shape_le3_width24_bounded_exact",
  "mp4_decode_pcm_integer_shape_le3_width32_bounded_exact",
  "mp4_decode_pcm_integer_shape_eq4_width8_bounded_exact",
  "mp4_decode_pcm_integer_shape_eq4_width16_bounded_exact",
  "mp4_decode_pcm_integer_shape_eq4_width24_bounded_exact",
  "mp4_decode_pcm_integer_shape_eq4_width32_bounded_exact",
  "mp4_decode_pcm_float_shape_le3_width32_bounded_exact",
  "mp4_decode_pcm_float_shape_le3_width64_bounded_exact",
  "mp4_decode_pcm_float_shape_eq4_width32_bounded_exact",
  "mp4_decode_pcm_float_shape_eq4_width64_bounded_exact",
];
const MP4_PCM_DECODE_ERROR_HARNESSES = [
  "mp4_decode_pcm_integer_error_width8_bounded_exact",
  "mp4_decode_pcm_integer_error_width16_bounded_exact",
  "mp4_decode_pcm_integer_error_width24_bounded_exact",
  "mp4_decode_pcm_integer_error_width32_bounded_exact",
  "mp4_decode_pcm_float_error_width32_bounded_exact",
  "mp4_decode_pcm_float_error_width64_bounded_exact",
];
const MP4_PCM_DECODE_SHAPE_ENUM_WIDE_HARNESSES = [
  "mp4_decode_pcm_integer_shape_wide_width8_bounded_exact",
  "mp4_decode_pcm_integer_shape_wide_width16_bounded_exact",
  "mp4_decode_pcm_integer_shape_wide_width24_bounded_exact",
  "mp4_decode_pcm_integer_shape_wide_width32_bounded_exact",
  "mp4_decode_pcm_float_shape_wide_width32_bounded_exact",
  "mp4_decode_pcm_float_shape_wide_width64_bounded_exact",
];
const MP4_PCM_FLOAT_CONVERSION_HARNESSES = [
  "mp4_pcm_float32_sample_exact",
  "mp4_pcm_float64_sample_exact",
];
const AVI_MOVI_TAG_HARNESSES = ["avi_movi_packet_tag_exact"];
const AVI_MOVI_COMPOSITION_HARNESSES = ["avi_movi_entry_decision_exact"];
const AVI_MOVI_SCAN_HARNESSES = ["avi_movi_scan_collection_bounded_exact"];
const AVI_STREAM_KIND_HARNESSES = ["avi_stream_kind_classification_bounded_exact"];
const AVI_STRH_DECLARATION_HARNESSES = ["avi_strh_declaration_bounded_exact"];
const AVI_STRH_PRESENCE_HARNESSES = ["avi_strh_presence_bounded_exact"];
const AVI_CLOCK_START_HARNESSES = ["avi_stream_start_tick_exact"];
const AVI_CLOCK_ADVANCE_HARNESSES = [
  "avi_tick_advance_sampled_exact",
  "avi_tick_advance_unsampled_exact",
];
const AVI_CLOCK_COMPOSITION_HARNESSES = [
  "avi_stream_clock_initial_exact",
  "avi_stream_clock_step_sampled_exact",
  "avi_stream_clock_step_unsampled_exact",
];
const AVI_CLOCK_ACCUMULATION_HARNESSES = [
  "avi_stream_clock_step_sampled_remainder_domain_exact",
  "avi_stream_clock_two_packet_unsampled_exact",
];
const AVI_STRF_DECLARATION_HARNESSES = ["avi_video_strf_declaration_bounded_exact"];
const AVI_STRF_AUDIO_DECLARATION_HARNESSES = ["avi_audio_strf_declaration_bounded_exact"];
const FORMAT_SIGNATURE_HARNESSES = ["format_signature_detection_bounded_exact"];
const AVI_STRF_CAPTURE_HARNESSES = [
  "avi_strl_entry_classification_exact",
  "avi_strf_capture_ordering_bounded_exact",
  "avi_strf_materialize_bounded_exact",
];
const AVI_WB_CONCATENATION_HARNESSES = ["avi_audio_wb_concatenation_bounded_exact"];
const AVI_PCM_INTEGRATION_HARNESSES = [
  "avi_audio_integer_conversion_bounded_exact",
  "avi_audio_float_conversion_bounded_exact",
  "avi_audio_decode_precedence_bounded_exact",
];
const AVI_PCM_NAN_HARNESSES = ["avi_audio_float32_nan_stereo_bounded_classification"];

const HARNESS_GROUPS = {
  "wav-riff": WAV_RIFF_HARNESSES,
  "wav-chunk-scan": WAV_CHUNK_SCAN_HARNESSES,
  "wav-range": WAV_RANGE_HARNESSES,
  "wav-pcm-layout": WAV_PCM_LAYOUT_HARNESSES,
  "wav-fmt": WAV_FMT_HARNESSES,
  "wav-writer-structure": WAV_WRITER_STRUCTURE_HARNESSES,
  "wav-pcm-conversion": WAV_PCM_CONVERSION_HARNESSES,
  "wav-pcm-float-conversion": WAV_PCM_FLOAT_CONVERSION_HARNESSES,
  "wav-pcm-stream-order": WAV_PCM_STREAM_ORDER_HARNESSES,
  "wav-decode-shape-enum": WAV_DECODE_SHAPE_ENUM_HARNESSES,
  "wav-decode-shape-enum-wide": WAV_DECODE_SHAPE_ENUM_WIDE_HARNESSES,
  "wav-decode-shape-enum-wider": WAV_DECODE_SHAPE_ENUM_WIDER_HARNESSES,
  "wav-decode-bounded-length": WAV_DECODE_BOUNDED_LENGTH_HARNESSES,
  "wav-writer-integer-encode": WAV_WRITER_INTEGER_ENCODE_HARNESSES,
  "wav-writer-float-encode": WAV_WRITER_FLOAT_ENCODE_HARNESSES,
  "wav-writer-stream-order": WAV_WRITER_STREAM_ORDER_HARNESSES,
  "wav-roundtrip": WAV_ROUNDTRIP_HARNESSES,
  "mp4-avi-boundary": MP4_AVI_BOUNDARY_HARNESSES,
  "mp4-scan": MP4_SCAN_HARNESSES,
  "mp4-table-chunk-map": MP4_TABLE_CHUNK_MAP_HARNESSES,
  "mp4-table-time": MP4_TABLE_TIME_HARNESSES,
  "mp4-table-finite-shape": MP4_TABLE_FINITE_SHAPE_HARNESSES,
  "mp4-pcm-declaration": MP4_PCM_DECLARATION_HARNESSES,
  "mp4-pcm-first-selection": MP4_PCM_FIRST_SELECTION_HARNESSES,
  "mp4-pcm-first-selection-len3": MP4_PCM_FIRST_SELECTION_LEN3_HARNESSES,
  "mp4-pcm-first-selection-bounded-len": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN_HARNESSES,
  "mp4-pcm-first-selection-bounded-len6": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN6_HARNESSES,
  "mp4-pcm-first-selection-bounded-len8": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN8_HARNESSES,
  "mp4-pcm-first-selection-bounded-len12": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN12_HARNESSES,
  "mp4-pcm-first-selection-bounded-len16": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN16_HARNESSES,
  "mp4-pcm-first-selection-bounded-len18": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN18_HARNESSES,
  "mp4-pcm-first-selection-bounded-len19": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN19_HARNESSES,
  "mp4-pcm-first-selection-bounded-len20": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN20_HARNESSES,
  "mp4-pcm-first-selection-bounded-len21": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN21_HARNESSES,
  "mp4-pcm-first-selection-bounded-len22": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN22_HARNESSES,
  "mp4-pcm-first-selection-bounded-len23": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN23_HARNESSES,
  "mp4-pcm-first-selection-bounded-len24": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN24_HARNESSES,
  "mp4-pcm-first-selection-bounded-len25": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN25_HARNESSES,
  "mp4-pcm-first-selection-bounded-len26": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN26_HARNESSES,
  "mp4-pcm-first-selection-bounded-len27": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN27_HARNESSES,
  "mp4-pcm-first-selection-bounded-len28": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN28_HARNESSES,
  "mp4-pcm-first-selection-bounded-len29": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN29_HARNESSES,
  "mp4-pcm-first-selection-bounded-len30": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN30_HARNESSES,
  "mp4-pcm-first-selection-bounded-len31": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN31_HARNESSES,
  "mp4-pcm-first-selection-bounded-len32": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN32_HARNESSES,
  "mp4-pcm-first-selection-bounded-len33": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN33_HARNESSES,
  "mp4-pcm-first-selection-bounded-len34": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN34_HARNESSES,
  "mp4-pcm-first-selection-bounded-len35": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN35_HARNESSES,
  "mp4-pcm-first-selection-bounded-len36": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN36_HARNESSES,
  "mp4-pcm-first-selection-bounded-len37": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN37_HARNESSES,
  "mp4-pcm-first-selection-bounded-len38": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN38_HARNESSES,
  "mp4-pcm-first-selection-bounded-len39": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN39_HARNESSES,
  "mp4-pcm-first-selection-bounded-len40": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN40_HARNESSES,
  "mp4-pcm-first-selection-bounded-len41": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN41_HARNESSES,
  "mp4-pcm-first-selection-bounded-len42": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN42_HARNESSES,
  "mp4-pcm-first-selection-bounded-len43": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN43_HARNESSES,
  "mp4-pcm-first-selection-bounded-len44": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN44_HARNESSES,
  "mp4-pcm-first-selection-bounded-len45": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN45_HARNESSES,
  "mp4-pcm-first-selection-bounded-len46": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN46_HARNESSES,
  "mp4-pcm-first-selection-bounded-len47": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN47_HARNESSES,
  "mp4-pcm-first-selection-bounded-len48": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN48_HARNESSES,
  "mp4-pcm-first-selection-bounded-len49": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN49_HARNESSES,
  "mp4-pcm-first-selection-bounded-len50": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN50_HARNESSES,
  "mp4-pcm-first-selection-bounded-len51": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN51_HARNESSES,
  "mp4-pcm-first-selection-bounded-len52": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN52_HARNESSES,
  "mp4-pcm-first-selection-bounded-len53": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN53_HARNESSES,
  "mp4-pcm-first-selection-bounded-len54": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN54_HARNESSES,
  "mp4-pcm-first-selection-bounded-len55": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN55_HARNESSES,
  "mp4-pcm-first-selection-bounded-len56": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN56_HARNESSES,
  "mp4-pcm-first-selection-bounded-len57": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN57_HARNESSES,
  "mp4-pcm-first-selection-bounded-len58": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN58_HARNESSES,
  "mp4-pcm-first-selection-bounded-len59": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN59_HARNESSES,
  "mp4-pcm-first-selection-bounded-len60": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN60_HARNESSES,
  "mp4-pcm-first-selection-bounded-len61": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN61_HARNESSES,
  "mp4-pcm-first-selection-bounded-len62": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN62_HARNESSES,
  "mp4-pcm-first-selection-bounded-len63": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN63_HARNESSES,
  "mp4-pcm-first-selection-bounded-len64": MP4_PCM_FIRST_SELECTION_BOUNDED_LEN64_HARNESSES,
  "mp4-pcm-track-inclusion": MP4_PCM_TRACK_INCLUSION_HARNESSES,
  "mp4-pcm-connection": MP4_PCM_CONNECTION_HARNESSES,
  "mp4-c1-production-seam": MP4_C1_PRODUCTION_SEAM_HARNESSES,
  "mp4-c1-chunk-loop": MP4_C1_CHUNK_LOOP_HARNESSES,
  "mp4-c1-size-exhaustion": MP4_C1_SIZE_EXHAUSTION_HARNESSES,
  "mp4-c1-caller-loop": MP4_C1_CALLER_LOOP_HARNESSES,
  "mp4-c1-caller-success": MP4_C1_CALLER_SUCCESS_HARNESSES,
  "mp4-c1-arbitrary-caller": MP4_C1_ARBITRARY_CALLER_HARNESSES,
  "mp4-c1-caller-adapter": MP4_C1_CALLER_ADAPTER_HARNESSES,
  "mp4-c1-spc2-outer-seam": MP4_C1_SPC2_OUTER_SEAM_HARNESSES,
  "mp4-pcm-extraction": MP4_PCM_EXTRACTION_HARNESSES,
  "mp4-pcm-stream-copy": MP4_PCM_STREAM_COPY_HARNESSES,
  "mp4-pcm-decode": MP4_PCM_DECODE_HARNESSES,
  "mp4-pcm-decode-shape-enum": MP4_PCM_DECODE_SHAPE_ENUM_HARNESSES,
  "mp4-pcm-decode-shape-enum-wide": MP4_PCM_DECODE_SHAPE_ENUM_WIDE_HARNESSES,
  "mp4-pcm-decode-error": MP4_PCM_DECODE_ERROR_HARNESSES,
  "mp4-pcm-float-conversion": MP4_PCM_FLOAT_CONVERSION_HARNESSES,
  "avi-movi-tag": AVI_MOVI_TAG_HARNESSES,
  "avi-movi-composition": AVI_MOVI_COMPOSITION_HARNESSES,
  "avi-movi-scan": AVI_MOVI_SCAN_HARNESSES,
  "avi-stream-kind": AVI_STREAM_KIND_HARNESSES,
  "avi-strh-declaration": AVI_STRH_DECLARATION_HARNESSES,
  "avi-strh-presence": AVI_STRH_PRESENCE_HARNESSES,
  "avi-clock-start": AVI_CLOCK_START_HARNESSES,
  "avi-clock-advance": AVI_CLOCK_ADVANCE_HARNESSES,
  "avi-clock-composition": AVI_CLOCK_COMPOSITION_HARNESSES,
  "avi-clock-accumulation": AVI_CLOCK_ACCUMULATION_HARNESSES,
  "avi-strf-declaration": AVI_STRF_DECLARATION_HARNESSES,
  "avi-strf-audio-declaration": AVI_STRF_AUDIO_DECLARATION_HARNESSES,
  "format-signature": FORMAT_SIGNATURE_HARNESSES,
  "avi-strf-capture": AVI_STRF_CAPTURE_HARNESSES,
  "avi-wb-concatenation": AVI_WB_CONCATENATION_HARNESSES,
  "avi-pcm-integration": AVI_PCM_INTEGRATION_HARNESSES,
  "avi-pcm-nan": AVI_PCM_NAN_HARNESSES,
};

// `assurance-pack` は legacy inventory を除く canonical local proof 全件を
// 1 回の controlled lane として選択する alias。個別 rerun group の membership
// や未指定全件 lane の意味論は変えない。cost matrix 用の選択単位であり、
// matrix row の `rerun_group` には書かない。
const ASSURANCE_PACK_GROUP = "assurance-pack";
const ASSURANCE_PACK_HARNESSES = [...new Set(Object.values(HARNESS_GROUPS).flat())];

const HARNESSES = [
  "decode_wav_never_panics_signed",
  "wav_frame_count_never_panics_signed",
  "read_wav_range_never_panics_signed",
  "wav_reads_never_panics_unsigned",
  "writer_round_trip_pcm_s16",
  "writer_round_trip_pcm_s24",
  "writer_round_trip_pcm_s32",
  "writer_round_trip_float32",
  "writer_round_trip_float64",
  ...WAV_RIFF_HARNESSES,
  ...WAV_CHUNK_SCAN_HARNESSES,
  ...WAV_RANGE_HARNESSES,
  ...WAV_PCM_LAYOUT_HARNESSES,
  ...WAV_FMT_HARNESSES,
  ...WAV_WRITER_STRUCTURE_HARNESSES,
  ...WAV_PCM_CONVERSION_HARNESSES,
  ...WAV_PCM_FLOAT_CONVERSION_HARNESSES,
  ...WAV_PCM_STREAM_ORDER_HARNESSES,
  ...WAV_DECODE_SHAPE_ENUM_HARNESSES,
  ...WAV_DECODE_SHAPE_ENUM_WIDE_HARNESSES,
  ...WAV_DECODE_SHAPE_ENUM_WIDER_HARNESSES,
  ...WAV_DECODE_BOUNDED_LENGTH_HARNESSES,
  ...WAV_WRITER_INTEGER_ENCODE_HARNESSES,
  ...WAV_WRITER_FLOAT_ENCODE_HARNESSES,
  ...WAV_WRITER_STREAM_ORDER_HARNESSES,
  ...WAV_ROUNDTRIP_HARNESSES,
  ...MP4_AVI_BOUNDARY_HARNESSES,
  ...MP4_SCAN_HARNESSES,
  ...MP4_TABLE_CHUNK_MAP_HARNESSES,
  ...MP4_TABLE_TIME_HARNESSES,
  ...MP4_TABLE_FINITE_SHAPE_HARNESSES,
  ...MP4_PCM_DECLARATION_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_LEN3_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN6_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN8_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN12_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN16_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN18_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN19_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN20_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN21_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN22_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN23_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN24_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN25_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN26_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN27_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN28_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN29_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN30_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN31_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN32_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN33_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN34_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN35_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN36_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN37_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN38_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN39_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN40_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN41_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN42_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN43_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN44_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN45_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN46_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN47_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN48_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN49_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN50_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN51_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN52_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN53_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN54_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN55_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN56_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN57_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN58_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN59_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN60_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN61_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN62_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN63_HARNESSES,
  ...MP4_PCM_FIRST_SELECTION_BOUNDED_LEN64_HARNESSES,
  ...MP4_PCM_TRACK_INCLUSION_HARNESSES,
  ...MP4_PCM_CONNECTION_HARNESSES,
  ...MP4_C1_PRODUCTION_SEAM_HARNESSES,
  ...MP4_C1_CHUNK_LOOP_HARNESSES,
  ...MP4_C1_SIZE_EXHAUSTION_HARNESSES,
  ...MP4_C1_CALLER_LOOP_HARNESSES,
  ...MP4_C1_CALLER_SUCCESS_HARNESSES,
  ...MP4_C1_ARBITRARY_CALLER_HARNESSES,
  ...MP4_C1_CALLER_ADAPTER_HARNESSES,
  ...MP4_C1_SPC2_OUTER_SEAM_HARNESSES,
  ...MP4_PCM_EXTRACTION_HARNESSES,
  ...MP4_PCM_STREAM_COPY_HARNESSES,
  ...MP4_PCM_DECODE_HARNESSES,
  ...MP4_PCM_DECODE_SHAPE_ENUM_HARNESSES,
  ...MP4_PCM_DECODE_SHAPE_ENUM_WIDE_HARNESSES,
  ...MP4_PCM_DECODE_ERROR_HARNESSES,
  ...MP4_PCM_FLOAT_CONVERSION_HARNESSES,
  ...AVI_MOVI_TAG_HARNESSES,
  ...AVI_MOVI_COMPOSITION_HARNESSES,
  ...AVI_MOVI_SCAN_HARNESSES,
  ...AVI_STREAM_KIND_HARNESSES,
  ...AVI_STRH_DECLARATION_HARNESSES,
  ...AVI_STRH_PRESENCE_HARNESSES,
  ...AVI_CLOCK_START_HARNESSES,
  ...AVI_CLOCK_ADVANCE_HARNESSES,
  ...AVI_CLOCK_COMPOSITION_HARNESSES,
  ...AVI_CLOCK_ACCUMULATION_HARNESSES,
  ...AVI_STRF_DECLARATION_HARNESSES,
  ...AVI_STRF_AUDIO_DECLARATION_HARNESSES,
  ...FORMAT_SIGNATURE_HARNESSES,
  ...AVI_STRF_CAPTURE_HARNESSES,
  ...AVI_WB_CONCATENATION_HARNESSES,
  ...AVI_PCM_INTEGRATION_HARNESSES,
  ...AVI_PCM_NAN_HARNESSES,
  "mp4_never_panics_ftyp_signed",
  "avi_never_panics_riff_signed",
  "containers_never_panics_unsigned",
  "detect_format_signature_rules",
  "mp4_writer_output_decodes",
  "avi_writer_output_decodes",
  "mutated_mp4_never_panics",
  "truncated_mp4_never_panics",
  "mutated_avi_never_panics",
  "truncated_avi_never_panics",
];

for (const [group, members] of Object.entries(HARNESS_GROUPS)) {
  const missing = members.filter((name) => !HARNESSES.includes(name));
  if (missing.length > 0) {
    verdict("fail", `harness group ${group} is not covered by registry: ${missing.join(", ")}`);
  }
}

// AL_KANI_HARNESSES="a,b,c" で登録済み名の subset だけを逐次実行する
// env-gated な追加(harness 分割・bound 調整の個別試行用)。未指定は
// 現行どおり全件 — 既定挙動は不変。未登録名は fail-closed で not_run。
const GROUP = process.env.AL_KANI_HARNESS_GROUP?.trim() || null;
const SUBSET = process.env.AL_KANI_HARNESSES
  ? new Set(
      process.env.AL_KANI_HARNESSES.split(",")
        .map((s) => s.trim())
        .filter(Boolean),
    )
  : null;
if (GROUP && SUBSET) {
  verdict("not_run", "AL_KANI_HARNESS_GROUP and AL_KANI_HARNESSES are mutually exclusive");
}
if (GROUP && GROUP !== ASSURANCE_PACK_GROUP && !HARNESS_GROUPS[GROUP]) {
  verdict(
    "not_run",
    `unknown harness group in AL_KANI_HARNESS_GROUP: ${GROUP} ` +
      `(registered: ${[ASSURANCE_PACK_GROUP, ...Object.keys(HARNESS_GROUPS)].join(", ")})`,
  );
}
if (SUBSET) {
  const unknown = [...SUBSET].filter((n) => !HARNESSES.includes(n));
  if (unknown.length > 0) {
    verdict(
      "not_run",
      `unknown harness name(s) in AL_KANI_HARNESSES: ${unknown.join(", ")} ` +
        `(registered: ${HARNESSES.length})`,
    );
  }
}
const SELECTED = GROUP
  ? GROUP === ASSURANCE_PACK_GROUP
    ? ASSURANCE_PACK_HARNESSES
    : HARNESS_GROUPS[GROUP]
  : SUBSET
    ? HARNESSES.filter((h) => SUBSET.has(h))
    : HARNESSES;

// script は base64 で渡す — wsl.exe → bash -lc の入れ子 quoting で
// 変数展開・$ 記号が壊れるのを避けるため。
const b64sh = (s) => `echo ${Buffer.from(s, "utf8").toString("base64")} | base64 -d | bash`;

// WSL 側: source mirror を先に1回更新(target/ だけ保持)→ mirror 内で
// 各 harness を実行。tar の対象は cargo build に必要な最小集合
// (Cargo.toml/Cargo.lock/.cargo/crates/dictionaries)。
// al-core/build.rs は祖先を遡って Cargo.lock を読み、al-media の
// lib test は crate 外の dictionaries/*.json を include_str! する。
if (distro !== "native") {
  const mirrorScript = [
    `dst="${WSL_MIRROR}"`,
    `mkdir -p "$dst"`,
    `find "$dst" -mindepth 1 -maxdepth 1 ! -name target -exec rm -rf {} +`,
    `tar -C '${repoDir}' -cf - Cargo.toml Cargo.lock .cargo crates dictionaries | tar -C "$dst" -xf -`,
  ].join(" && ");
  const mirror = spawnSync("wsl.exe", ["-d", distro, "--", "bash", "-lc", b64sh(mirrorScript)], {
    encoding: "utf8",
    timeout: 300_000,
  });
  if (mirror.status !== 0) {
    verdict(
      "not_run",
      `source mirror into WSL ${distro} failed ` +
        `(exit ${mirror.status}): ${(mirror.stderr ?? "").trim()}`,
    );
  }
}

const GNU_TIME =
  distro === "native"
    ? fs.existsSync("/usr/bin/time")
    : wslProbe(distro, "test -x /usr/bin/time").status === 0;

function runKani(harness) {
  // al#274: representative proofs adopted per-harness #[kani::stub] models.
  // `-Z stubbing` only enables the attribute mechanism; harnesses without
  // stub attributes keep the same verification semantics, so the lane does
  // not need a second env-gated mode.
  const kaniArgs = ["kani", "-p", PACKAGE, "--tests", "--harness", harness, "-Z", "stubbing"];
  if (distro === "native") {
    const args = GNU_TIME ? ["/usr/bin/time", "-v", "cargo", ...kaniArgs] : ["cargo", ...kaniArgs];
    return spawnSync(args[0], args.slice(1), {
      cwd: repoDir,
      encoding: "utf8",
      timeout: TIMEOUT_MS,
      maxBuffer: 64 * 1024 * 1024,
    });
  }
  const cargoCommand = GNU_TIME
    ? `/usr/bin/time -v cargo ${kaniArgs.join(" ")}`
    : `cargo ${kaniArgs.join(" ")}`;
  const script = `cd "${WSL_MIRROR}" && env -u GIT_DIR -u GIT_WORK_TREE ${cargoCommand}`;
  return spawnSync("wsl.exe", ["-d", distro, "--", "bash", "-lc", b64sh(script)], {
    encoding: "utf8",
    timeout: TIMEOUT_MS,
    maxBuffer: 64 * 1024 * 1024,
  });
}

function cleanupOrphans() {
  // spawnSync timeout kills wsl.exe, but the WSL-side verifier
  // processes can survive as orphans and keep burning CPU — clean
  // them up so a timed-out harness leaves nothing behind. Scope by
  // the mirror path: cbmc/kani-driver args contain the .out under
  // it, so only this lane's proofs are matched.
  wslProbe(distro, `pkill -f 'al-formal-kani/src' ; pkill -f 'cargo kani -p ${PACKAGE}' ; true`);
}

if (LOG_DIR) fs.mkdirSync(LOG_DIR, { recursive: true });
const results = [];
for (const harness of SELECTED) {
  const startedAt = performance.now();
  const startedAtIso = new Date().toISOString();
  const r = runKani(harness);
  const endedAtIso = new Date().toISOString();
  const elapsedMs = Math.round(performance.now() - startedAt);
  const out = `${r.stdout ?? ""}\n${r.stderr ?? ""}`;
  const timedOut = r.error?.code === "ETIMEDOUT";
  const maxRssKb = out.match(/Maximum resident set size \(kbytes\):\s*(\d+)/)?.[1];
  if (timedOut && distro !== "native") cleanupOrphans();
  if (LOG_DIR) {
    fs.writeFileSync(
      path.join(LOG_DIR, `kani-${harness}.txt`),
      `# exit=${r.status} signal=${r.signal ?? ""} timedOut=${timedOut} error=${r.error?.code ?? ""} elapsed_ms=${elapsedMs} max_rss_kb=${maxRssKb ?? "unmeasured"}\n${out}`,
    );
  }
  results.push({
    harness,
    ok: /VERIFICATION:- SUCCESSFUL/.test(out),
    bad: /VERIFICATION:- FAILED/.test(out),
    timedOut,
    status: r.status,
    started_at: startedAtIso,
    ended_at: endedAtIso,
    elapsed_ms: elapsedMs,
    max_rss_kb: maxRssKb ? Number(maxRssKb) : null,
    peak_memory_measurement: GNU_TIME ? "/usr/bin/time -v" : "unmeasured",
    tail: out.trim().split(/\r?\n/).slice(-8).join("\n"),
  });
}

const verified = results.filter((r) => r.ok).map((r) => r.harness);
const failedList = results.filter((r) => r.bad);
const stalled = results.filter((r) => !r.ok && !r.bad);
const measuredRss = results.map((r) => r.max_rss_kb).filter((v) => typeof v === "number");
// Additive lane-level cost summary. `details` remains the per-harness
// array for compatibility; this object only aggregates the selected run.
const costSummary = {
  selected_proofs: SELECTED.length,
  verified_proofs: verified.length,
  total_elapsed_ms: results.reduce((sum, r) => sum + r.elapsed_ms, 0),
  max_observed_rss_kb: measuredRss.length > 0 ? Math.max(...measuredRss) : null,
  rss_measured_proofs: measuredRss.length,
  peak_memory_measurement: GNU_TIME ? "/usr/bin/time -v" : "unmeasured",
};

if (failedList.length > 0) {
  verdict(
    "fail",
    `${failedList.length} harness(es) failed verification ` +
      `(${verified.length} verified): ` +
      failedList.map((r) => r.harness).join(", "),
    { env: distro, details: results, cost_summary: costSummary },
  );
}
if (stalled.length === 0) {
  verdict("pass", `all ${verified.length} kani harness(es) verified`, {
    env: distro,
    details: results,
    cost_summary: costSummary,
  });
}
verdict(
  "not_run",
  `${verified.length}/${SELECTED.length} harness(es) verified; ` +
    `incomplete: ${stalled.map((r) => `${r.harness}(${r.timedOut ? `timeout ${TIMEOUT_MS}ms` : `exit ${r.status}`})`).join(", ")}`,
  { env: distro, details: results, cost_summary: costSummary },
);
