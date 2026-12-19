//! Issue #464: 固定 Source fixture の実画面 pixel を製品 light/dark theme で
//! golden 比較する interactive Windows lane。
//!
//! 通常の `cargo test` では実画面 test は ignored のまま。live path は
//! `AL_THEME_SOURCE_LIVE=1` と `AL_THEME_SOURCE_MODE=light|dark` の両方が
//! 厳密に指定された場合だけ開く。user preferences・個人 file・物理
//! mouse/keyboard 入力は使わず、window capture と比較だけを行う。

#![cfg(feature = "gpui-real")]

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use al_gui::theme;
use al_gui::view::screen::WAVEFORM_KEY;
use al_testkit::temp::TempDir;
use common::scenario::{al_scenario_report, al_view, source_spec};
use common::{FRAMES, GAP, SAMPLE_RATE};
use ruviform_ui::WindowSpec;
use ruviform_ui::view::{AttachEpochAllocator, ComponentKey, ViewHost};
use ruviform_ui_gpui::{CaptureMeta, RealOsGuiTest, RealWindowMount, RealWindowOptions, ViewMount};
use ruviform_ui_test::golden::{
    self, BaselineApproval, BaselineStore, CapturePath, ChannelTolerance, DiffPolicy,
    EnvironmentMeta, GoldenComparison, GoldenError, GoldenKey, GoldenVerdict, RgbaImage,
};
use ruviform_ui_test::{
    CaptureOutcome, CaseId, RunId, ScenarioCapability, ScenarioDriver, ScenarioId, ScenarioReport,
    ScenarioVerdict, SemanticGuiTest, TargetQuery, VisualGuiTest, record_golden_step,
};
use serde::Deserialize;
use serde_json::json;

const LIVE_ENV: &str = "AL_THEME_SOURCE_LIVE";
const MODE_ENV: &str = "AL_THEME_SOURCE_MODE";
const APPROVE_ENV: &str = "AL_THEME_SOURCE_APPROVE";
const APPROVED_BY_ENV: &str = "AL_THEME_SOURCE_APPROVED_BY";
const APPROVAL_NOTE_ENV: &str = "AL_THEME_SOURCE_APPROVAL_NOTE";
const STORY_ID: &str = "al.source.theme";
const CASE_ID: &str = "theme-source-real";
const SCENARIO_ID: &str = "al.source.theme";
const GOLDEN_REVISION: &str = "al-source-v1";
const PRINTWINDOW_BACKEND: &str = "win32-printwindow";
const BITBLT_SCREEN_BACKEND: &str = "win32-bitblt-screen";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    fn theme_name(self) -> String {
        format!("audiolens-{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureScope {
    TargetClient,
    ScreenFallback,
    Unknown,
}

/// capture metadata のうち golden 判定に必要な値。実 window を必要とせず
/// 純粋 test が同じ判定へ fixture を注入できるよう独立させる。
#[derive(Debug, Clone, Copy, PartialEq)]
struct FrameFacts {
    width: u32,
    height: u32,
    scale_factor: f64,
    backend: &'static str,
    scope: CaptureScope,
}

impl FrameFacts {
    fn measured(meta: CaptureMeta) -> Self {
        let scope = match meta.backend {
            PRINTWINDOW_BACKEND => CaptureScope::TargetClient,
            BITBLT_SCREEN_BACKEND => CaptureScope::ScreenFallback,
            _ => CaptureScope::Unknown,
        };
        Self {
            width: meta.width,
            height: meta.height,
            scale_factor: meta.scale_factor,
            backend: meta.backend,
            scope,
        }
    }
}

struct ValidCapture {
    key: GoldenKey,
    environment: EnvironmentMeta,
}

enum CaptureValidation {
    Valid(Box<ValidCapture>),
    Unsupported { reason: String },
    Fail { reason: String },
}

#[derive(Debug)]
enum CaptureEvaluation {
    Compared(Box<GoldenComparison>),
    Unsupported { reason: String },
    Fail { reason: String },
}

fn strict_policy() -> DiffPolicy {
    DiffPolicy {
        channel_tolerance: ChannelTolerance::uniform(0),
        mask: Vec::new(),
    }
}

fn key_for_mode(mode: ThemeMode, scale_factor: f64) -> GoldenKey {
    GoldenKey {
        story_id: STORY_ID.to_string(),
        theme: mode.theme_name(),
        state: "idle".to_string(),
        driver_class: PRINTWINDOW_BACKEND.to_string(),
        os_class: "windows".to_string(),
        gpu_class: None,
        scale_factor,
        font_class: None,
        revision: GOLDEN_REVISION.to_string(),
    }
}

fn key_matches_mode(key: &GoldenKey, mode: ThemeMode) -> bool {
    key.theme == mode.theme_name()
}

fn ruviform_lock_revision() -> String {
    const LOCK: &str = include_str!("../../../Cargo.lock");
    LOCK.lines()
        .find_map(|line| {
            line.strip_prefix("source = \"git+https://github.com/scarecrow173/ruviform.git#")?
                .strip_suffix('"')
                .map(str::to_string)
        })
        .expect("Cargo.lock pins the ruviform revision")
}

fn environment(meta: FrameFacts) -> EnvironmentMeta {
    EnvironmentMeta {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        os_version: None,
        backend: meta.backend.to_string(),
        backend_detail: Some(format!(
            "gpui real window OsCapturedFrame backend = {}",
            meta.backend
        )),
        gpu: None,
        scale_factor: meta.scale_factor,
        font_set: None,
        capture: CapturePath::RealWindow,
        ruviform_revision: ruviform_lock_revision(),
        tool_revision: repo_sha(),
    }
}

/// capture metadata・frame・選択 mode の純粋判定。画像 file や実 window を
/// 必要とせず、不可 backend・fallback 画像素性・寸法/scale 不整合を
/// 比較前に拒否する。
fn validate_capture(
    meta: Option<FrameFacts>,
    frame: &RgbaImage,
    mode: ThemeMode,
) -> CaptureValidation {
    let Some(meta) = meta else {
        return CaptureValidation::Fail {
            reason: "capture_metadata_missing".to_string(),
        };
    };
    if !meta.scale_factor.is_finite() || meta.scale_factor <= 0.0 {
        return CaptureValidation::Fail {
            reason: format!("capture_scale_invalid: {}", meta.scale_factor),
        };
    }
    if meta.width == 0 || meta.height == 0 {
        return CaptureValidation::Fail {
            reason: format!("capture_metadata_zero_size: {}x{}", meta.width, meta.height),
        };
    }
    if meta.width != frame.width() || meta.height != frame.height() {
        return CaptureValidation::Fail {
            reason: format!(
                "capture_dimensions_mismatch: metadata {}x{} frame {}x{}",
                meta.width,
                meta.height,
                frame.width(),
                frame.height()
            ),
        };
    }
    if frame.pixel_count() == 0 {
        return CaptureValidation::Fail {
            reason: "captured frame carried no pixels".to_string(),
        };
    }
    if meta.backend == BITBLT_SCREEN_BACKEND || meta.scope == CaptureScope::ScreenFallback {
        return CaptureValidation::Unsupported {
            reason: "screen_fallback_capture_prohibited".to_string(),
        };
    }
    if meta.backend != PRINTWINDOW_BACKEND || meta.scope != CaptureScope::TargetClient {
        return CaptureValidation::Unsupported {
            reason: format!("unknown_or_non_client_capture_backend: {}", meta.backend),
        };
    }

    let key = key_for_mode(mode, meta.scale_factor);
    if !key_matches_mode(&key, mode) {
        return CaptureValidation::Fail {
            reason: format!("key_mode_mismatch: {} != {}", key.theme, mode.as_str()),
        };
    }
    CaptureValidation::Valid(Box::new(ValidCapture {
        key,
        environment: environment(meta),
    }))
}

fn blocked_comparison(
    key: &GoldenKey,
    environment: Option<&EnvironmentMeta>,
    reason: &str,
    detail: String,
) -> GoldenComparison {
    GoldenComparison {
        report: golden::blocked(key, environment, reason, detail),
        diff_image: None,
    }
}

/// validated capture を承認済み baseline と比較する。未承認 baseline は
/// 比較へ進まず `blocked`、store/codec の不整合は harness error として返す。
fn evaluate_capture(
    mode: ThemeMode,
    meta: Option<FrameFacts>,
    frame: &RgbaImage,
    store: &BaselineStore,
) -> Result<CaptureEvaluation, GoldenError> {
    let valid = match validate_capture(meta, frame, mode) {
        CaptureValidation::Valid(valid) => valid,
        CaptureValidation::Unsupported { reason } => {
            return Ok(CaptureEvaluation::Unsupported { reason });
        }
        CaptureValidation::Fail { reason } => {
            return Ok(CaptureEvaluation::Fail { reason });
        }
    };

    if let Some(baseline) = store.read(&valid.key)?
        && baseline.sidecar.approval.is_none()
    {
        return Ok(CaptureEvaluation::Compared(Box::new(blocked_comparison(
            &valid.key,
            Some(&valid.environment),
            "baseline_unapproved",
            "baseline exists without an approval record".to_string(),
        ))));
    }

    let comparison = store.compare(&valid.key, frame, Some(&valid.environment))?;
    Ok(CaptureEvaluation::Compared(Box::new(comparison)))
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root canonicalizes")
}

fn evidence_root() -> PathBuf {
    workspace_root().join("evidence/al464/theme-source")
}

fn baseline_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/theme-source")
}

fn repo_sha() -> Option<String> {
    if let Ok(sha) = std::env::var("GITHUB_SHA") {
        return Some(sha);
    }
    Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(workspace_root())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|sha| sha.trim().to_string())
        .filter(|sha| !sha.is_empty())
}

fn base_environment(mode: ThemeMode, environment_kind: &str) -> serde_json::Value {
    json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "environment_kind": environment_kind,
        "repo_sha": repo_sha(),
        "ruviform_revision": ruviform_lock_revision(),
        "theme_mode": mode.as_str(),
        "window_logical_size": { "width": 1280, "height": 800 },
        "fixture": {
            "frames": FRAMES,
            "sample_rate": SAMPLE_RATE,
            "gap_frames": [GAP.start, GAP.end],
            "bins": 64,
        },
        "physical_input_used": false,
    })
}

fn startup_blocked_report(mode: ThemeMode, error: impl std::fmt::Display) -> ScenarioReport {
    let mut report = ScenarioReport::new(
        RunId::new(format!("run-al464-theme-source-{}", mode.as_str())),
        ScenarioId::new(SCENARIO_ID),
        Some(CaseId::new(CASE_ID)),
        ScenarioDriver::RealOs,
    );
    report.required = visual_capability_set();
    report.verdict = ScenarioVerdict::NotRun;
    report.observed = Some(json!({
        "observed": "environment_blocked",
        "reason": "real_window_session_not_started",
    }));
    report.environment = Some(base_environment(mode, "deterministic-backend"));
    report.detail = Some(format!("real-window session could not start: {error}"));
    report.cleanup = Some(json!({ "real_window_session": "not_started" }));
    report
}

fn visual_capability_set() -> std::collections::BTreeSet<ScenarioCapability> {
    std::collections::BTreeSet::from([ScenarioCapability::VisualCapture])
}

fn stage_candidate(
    store: &BaselineStore,
    key: &GoldenKey,
    image: &RgbaImage,
    environment: &EnvironmentMeta,
    mode: ThemeMode,
) -> Result<PathBuf, GoldenError> {
    let root = evidence_root().join("candidates").join(mode.as_str());
    std::fs::create_dir_all(&root).map_err(GoldenError::Io)?;
    store.write_candidate(&root, key, image, Some(environment), &strict_policy())?;
    Ok(BaselineStore::new(&root).paths(key).0)
}

#[derive(Deserialize)]
struct CandidateKeySidecar {
    key: GoldenKey,
}

fn discover_staged_candidate_key(
    candidate_mode_root: &Path,
    mode: ThemeMode,
) -> Result<GoldenKey, String> {
    let dir = candidate_mode_root
        .join(STORY_ID)
        .join(mode.theme_name())
        .join("idle");
    let entries = std::fs::read_dir(&dir)
        .map_err(|error| format!("staged candidate directory {}: {error}", dir.display()))?;
    let mut sidecars = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|error| format!("read staged candidate directory {}: {error}", dir.display()))?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            sidecars.push(path);
        }
    }
    sidecars.sort();
    if sidecars.len() != 1 {
        return Err(format!(
            "staged candidate must be exactly one sidecar for {}, found {}",
            mode.as_str(),
            sidecars.len()
        ));
    }
    let path = &sidecars[0];
    let bytes = std::fs::read(path)
        .map_err(|error| format!("read candidate sidecar {}: {error}", path.display()))?;
    let parsed: CandidateKeySidecar = serde_json::from_slice(&bytes)
        .map_err(|error| format!("parse candidate sidecar {}: {error}", path.display()))?;
    let key = parsed.key;
    if !key.scale_factor.is_finite() || key.scale_factor <= 0.0 {
        return Err(format!(
            "candidate key scale is invalid: {}",
            key.scale_factor
        ));
    }
    let expected = key_for_mode(mode, key.scale_factor);
    if key.canonical() != expected.canonical() {
        return Err(format!(
            "candidate key mismatch: expected {}, found {}",
            expected.canonical(),
            key.canonical()
        ));
    }
    Ok(key)
}

fn validate_candidate_for_approval(
    candidate: &golden::Baseline,
    expected_repo_sha: &str,
) -> Result<(), String> {
    if candidate.sidecar.approval.is_some() {
        return Err("staged candidate already carries an approval record".to_string());
    }
    if candidate.sidecar.policy != strict_policy() {
        return Err("staged candidate policy is not the strict zero-tolerance policy".to_string());
    }
    let environment = candidate
        .sidecar
        .environment
        .as_ref()
        .ok_or_else(|| "staged candidate lacks capture environment metadata".to_string())?;
    if environment.backend != PRINTWINDOW_BACKEND || environment.capture != CapturePath::RealWindow
    {
        return Err(format!(
            "staged candidate capture path is not validated printwindow real-window capture: {}",
            environment.backend
        ));
    }
    let candidate_sha = environment
        .tool_revision
        .as_deref()
        .ok_or_else(|| "staged candidate lacks the capture checkout repo_sha".to_string())?;
    if candidate_sha != expected_repo_sha {
        return Err(format!(
            "stale staged candidate repo_sha: candidate {candidate_sha}, current {expected_repo_sha}"
        ));
    }
    Ok(())
}

fn promote_staged_candidate(
    candidate_mode_root: &Path,
    baseline_root: &Path,
    mode: ThemeMode,
    approval: BaselineApproval,
    expected_repo_sha: &str,
) -> Result<PathBuf, String> {
    if approval.approved_by.trim().is_empty() {
        return Err(format!("{APPROVED_BY_ENV} must not be empty"));
    }
    if expected_repo_sha.trim().is_empty() {
        return Err("current checkout repo_sha is required".to_string());
    }
    let key = discover_staged_candidate_key(candidate_mode_root, mode)?;
    let candidate_store = BaselineStore::new(candidate_mode_root);
    let candidate = candidate_store
        .read(&key)
        .map_err(|error| format!("validate staged candidate through the store: {error}"))?
        .ok_or_else(|| "staged candidate disappeared before promotion".to_string())?;
    validate_candidate_for_approval(&candidate, expected_repo_sha)?;

    let baseline_store = BaselineStore::new(baseline_root);
    baseline_store
        .promote(candidate_mode_root, &key, &approval)
        .map_err(|error| format!("promote staged candidate through the store: {error}"))?;
    let persisted = baseline_store
        .read(&key)
        .map_err(|error| format!("validate promoted baseline through the store: {error}"))?
        .ok_or_else(|| "promoted baseline is missing after promotion".to_string())?;
    if persisted.sidecar.approval.as_ref() != Some(&approval) {
        return Err("promoted baseline approval metadata does not match the request".to_string());
    }
    Ok(baseline_store.paths(&key).0)
}

fn capture_live_report(gui: &mut RealOsGuiTest, mode: ThemeMode) -> ScenarioReport {
    let mut report = al_scenario_report(
        gui,
        &format!("run-al464-theme-source-{}", mode.as_str()),
        SCENARIO_ID,
        CASE_ID,
    );
    report.required = visual_capability_set();
    report.expected = Some(json!({
        "source_fixture": "fixed 4800 frames / 48000 Hz / NaN gap [1200,1440) / 64 bins",
        "capture_backend": PRINTWINDOW_BACKEND,
        "capture_scope": "target_client",
        "theme": mode.theme_name(),
        "policy": { "channel_tolerance": 0, "mask": [], "allowed_diff_pixels": 0 },
    }));
    report.environment = Some(base_environment(mode, "real-window"));

    let window = *gui.windows().first().expect("one real window was mounted");
    let target = gui
        .resolve_target(
            &TargetQuery::new(window, al_view()).component(ComponentKey::from(WAVEFORM_KEY)),
        )
        .expect("resolve waveform target");
    report.targets = vec![target.clone()];

    gui.settle().expect("settle before the single capture");
    let outcome = gui
        .capture_frame(&target)
        .expect("capture target pins remain valid");
    let CaptureOutcome::Captured(image) = outcome else {
        let (verdict, reason) = match outcome {
            CaptureOutcome::Unsupported { reason } => (ScenarioVerdict::Unsupported, reason),
            CaptureOutcome::NotRun { reason } => (ScenarioVerdict::NotRun, reason),
            CaptureOutcome::Captured(_) => unreachable!(),
            _ => (
                ScenarioVerdict::NotRun,
                "unrecognized_capture_outcome".to_string(),
            ),
        };
        report.verdict = verdict;
        report.observed = Some(json!({
            "capture": verdict.as_str(),
            "reason": reason,
        }));
        report.detail = Some(format!("pixel capture {}: {reason}", verdict.as_str()));
        return report;
    };

    let facts = gui.last_capture_meta().map(FrameFacts::measured);
    let store = BaselineStore::new(baseline_root());
    let evaluation = evaluate_capture(mode, facts, &image, &store)
        .expect("golden store/codec failure is a harness failure");
    let mut capture_observed = json!({
        "backend": facts.map(|facts| facts.backend),
        "width": facts.map(|facts| facts.width),
        "height": facts.map(|facts| facts.height),
        "scale_factor": facts.map(|facts| facts.scale_factor),
        "frame_width": image.width(),
        "frame_height": image.height(),
        "pixel_count": image.pixel_count(),
    });
    report.observed = Some(json!({ "capture": capture_observed }));

    match evaluation {
        CaptureEvaluation::Compared(mut comparison) => {
            if comparison.report.verdict == GoldenVerdict::Blocked
                && comparison.report.reason == "baseline_missing"
                && let CaptureValidation::Valid(valid) = validate_capture(facts, &image, mode)
            {
                let candidate =
                    stage_candidate(&store, &valid.key, &image, &valid.environment, mode)
                        .expect("write unapproved review candidate");
                comparison
                    .report
                    .artifacts
                    .push(candidate.display().to_string());
            }
            report.verdict = ScenarioVerdict::from(comparison.report.verdict);
            report.detail = Some(format!(
                "golden {}: {}",
                comparison.report.verdict.as_str(),
                comparison.report.detail
            ));
            if let Some(stats) = &comparison.report.stats {
                capture_observed["compared_pixels"] = json!(stats.compared_pixels);
                capture_observed["mismatched_pixels"] = json!(stats.mismatched_pixels);
                capture_observed["diff_ratio"] = json!(stats.diff_ratio);
            }
            record_golden_step(&mut report, &comparison);
            if let Some(observed) = report.observed.as_mut().and_then(|v| v.as_object_mut()) {
                observed.insert("capture".to_string(), capture_observed);
            }
        }
        CaptureEvaluation::Unsupported { reason } => {
            report.verdict = ScenarioVerdict::Unsupported;
            report.detail = Some(format!("capture rejected as unsupported: {reason}"));
        }
        CaptureEvaluation::Fail { reason } => {
            report.verdict = ScenarioVerdict::Fail;
            report.detail = Some(format!("capture validation failed: {reason}"));
        }
    }
    report
}

fn live_report(mode: ThemeMode) -> ScenarioReport {
    let spec = source_spec();
    let mut host = ViewHost::new(al_view(), AttachEpochAllocator::new().mint());
    host.mount(spec).expect("source fixture mounts");
    host.drain_events();
    let resolved = theme::resolve(mode.as_str())
        .unwrap_or_else(|error| panic!("{} theme must resolve: {error}", mode.as_str()));
    assert_eq!(resolved.mode(), mode.as_str());

    let outcome = RealOsGuiTest::run(
        vec![RealWindowMount {
            window: WindowSpec::default(),
            view: ViewMount {
                host,
                theme: Some(resolved),
            },
        }],
        RealWindowOptions::default(),
        |gui| capture_live_report(gui, mode),
    );
    outcome.unwrap_or_else(|error| startup_blocked_report(mode, error))
}

fn write_live_report(report: &ScenarioReport, mode: ThemeMode) -> PathBuf {
    let root = evidence_root();
    std::fs::create_dir_all(&root).expect("create evidence root");
    let path = root.join(format!("theme-source-{}.json", mode.as_str()));
    let bytes = serde_json::to_vec_pretty(report).expect("serialize report");
    std::fs::write(&path, bytes).expect("write report");
    path
}

fn strict_mode() -> ThemeMode {
    let raw = std::env::var(MODE_ENV)
        .unwrap_or_else(|_| panic!("set {MODE_ENV}=light or {MODE_ENV}=dark explicitly"));
    ThemeMode::parse(&raw)
        .unwrap_or_else(|| panic!("{MODE_ENV} must be exactly 'light' or 'dark', got {raw:?}"))
}

fn strict_live_mode() -> ThemeMode {
    assert_eq!(
        std::env::var(LIVE_ENV).as_deref(),
        Ok("1"),
        "set {LIVE_ENV}=1 explicitly for the interactive Windows lane"
    );
    strict_mode()
}

fn approval_from_env() -> BaselineApproval {
    let approved_by = std::env::var(APPROVED_BY_ENV)
        .unwrap_or_else(|_| panic!("set {APPROVED_BY_ENV} to the operator identity"))
        .trim()
        .to_string();
    assert!(
        !approved_by.is_empty(),
        "{APPROVED_BY_ENV} must not be empty"
    );
    let note = std::env::var(APPROVAL_NOTE_ENV)
        .ok()
        .map(|note| note.trim().to_string())
        .filter(|note| !note.is_empty());
    BaselineApproval { approved_by, note }
}

#[test]
#[ignore = "interactive Windows desktop only"]
fn theme_source_real_comparison() {
    let mode = strict_live_mode();
    let report = live_report(mode);
    let path = write_live_report(&report, mode);
    assert_ne!(
        report.verdict,
        ScenarioVerdict::Fail,
        "theme source real comparison failed; report: {}",
        path.display()
    );
}

#[test]
#[ignore = "interactive Windows desktop only"]
fn theme_source_real_approval() {
    match std::env::var(APPROVE_ENV).as_deref() {
        Ok("1") => {}
        Ok(raw) => panic!("{APPROVE_ENV} must be exactly '1', got {raw:?}"),
        Err(_) => {
            eprintln!("skipping approval lane: set {APPROVE_ENV}=1 explicitly to promote");
            return;
        }
    }
    let mode = strict_mode();
    let approval = approval_from_env();
    let expected_repo_sha = repo_sha().expect("approval requires the current checkout repo_sha");
    let path = promote_staged_candidate(
        &evidence_root().join("candidates").join(mode.as_str()),
        &baseline_root(),
        mode,
        approval,
        &expected_repo_sha,
    )
    .unwrap_or_else(|error| panic!("approve {} candidate: {error}", mode.as_str()));
    eprintln!("approved {} baseline: {}", mode.as_str(), path.display());
}

#[cfg(test)]
mod pure {
    use super::*;

    fn image() -> RgbaImage {
        RgbaImage::solid(4, 3, [20, 40, 60, 255])
    }

    fn facts(width: u32, height: u32) -> FrameFacts {
        FrameFacts {
            width,
            height,
            scale_factor: 1.0,
            backend: PRINTWINDOW_BACKEND,
            scope: CaptureScope::TargetClient,
        }
    }

    fn approve(
        store: &BaselineStore,
        staging: &Path,
        key: &GoldenKey,
        baseline: &RgbaImage,
        policy: &DiffPolicy,
    ) {
        store
            .write_candidate(staging, key, baseline, None, policy)
            .expect("write synthetic candidate");
        store
            .promote(
                staging,
                key,
                &BaselineApproval {
                    approved_by: "pure-test".to_string(),
                    note: Some("synthetic pure-fixture approval".to_string()),
                },
            )
            .expect("promote synthetic candidate");
    }

    fn compared(result: CaptureEvaluation) -> GoldenComparison {
        let CaptureEvaluation::Compared(comparison) = result else {
            panic!("expected a comparison, got {result:?}");
        };
        *comparison
    }

    #[test]
    fn mode_keys_are_separate_and_same_image_cannot_cross_modes() {
        let light = key_for_mode(ThemeMode::Light, 1.0);
        let dark = key_for_mode(ThemeMode::Dark, 1.0);
        assert_ne!(light.canonical(), dark.canonical());
        assert!(key_matches_mode(&light, ThemeMode::Light));
        assert!(key_matches_mode(&dark, ThemeMode::Dark));
        assert!(!key_matches_mode(&light, ThemeMode::Dark));

        let dir = TempDir::new("al464-mode-keys");
        let staging = TempDir::new("al464-mode-keys-staging");
        let store = BaselineStore::new(dir.to_path_buf());
        approve(&store, &staging, &light, &image(), &strict_policy());

        let pass = compared(
            evaluate_capture(ThemeMode::Light, Some(facts(4, 3)), &image(), &store)
                .expect("light comparison"),
        );
        assert_eq!(pass.report.verdict, GoldenVerdict::Pass);
        let missing = compared(
            evaluate_capture(ThemeMode::Dark, Some(facts(4, 3)), &image(), &store)
                .expect("dark comparison"),
        );
        assert_eq!(missing.report.verdict, GoldenVerdict::Blocked);
        assert_eq!(missing.report.reason, "baseline_missing");
    }

    #[test]
    fn identical_image_passes_with_positive_comparison_count() {
        let dir = TempDir::new("al464-identical");
        let staging = TempDir::new("al464-identical-staging");
        let store = BaselineStore::new(dir.to_path_buf());
        let key = key_for_mode(ThemeMode::Light, 1.0);
        approve(&store, &staging, &key, &image(), &strict_policy());

        let comparison = compared(
            evaluate_capture(ThemeMode::Light, Some(facts(4, 3)), &image(), &store)
                .expect("comparison"),
        );
        assert_eq!(comparison.report.verdict, GoldenVerdict::Pass);
        let stats = comparison.report.stats.expect("comparison stats");
        assert_eq!(stats.compared_pixels, 12);
        assert_eq!(stats.mismatched_pixels, 0);
    }

    #[test]
    fn one_pixel_change_fails() {
        let dir = TempDir::new("al464-one-pixel");
        let staging = TempDir::new("al464-one-pixel-staging");
        let store = BaselineStore::new(dir.to_path_buf());
        let key = key_for_mode(ThemeMode::Dark, 1.0);
        approve(&store, &staging, &key, &image(), &strict_policy());
        let mut actual = image();
        let mut pixel = actual.pixel(1, 1).expect("pixel");
        pixel[0] = pixel[0].wrapping_add(1);
        actual.set_pixel(1, 1, pixel);

        let comparison = compared(
            evaluate_capture(ThemeMode::Dark, Some(facts(4, 3)), &actual, &store)
                .expect("comparison"),
        );
        assert_eq!(comparison.report.verdict, GoldenVerdict::Fail);
        assert_eq!(comparison.report.reason, "tolerance_exceeded");
        assert_eq!(comparison.report.stats.expect("stats").mismatched_pixels, 1);
    }

    #[test]
    fn missing_unapproved_and_empty_baselines_are_blocked() {
        let dir = TempDir::new("al464-blocked");
        let store = BaselineStore::new(dir.to_path_buf());
        let key = key_for_mode(ThemeMode::Light, 1.0);

        let missing = compared(
            evaluate_capture(ThemeMode::Light, Some(facts(4, 3)), &image(), &store)
                .expect("missing comparison"),
        );
        assert_eq!(missing.report.verdict, GoldenVerdict::Blocked);
        assert_eq!(missing.report.reason, "baseline_missing");

        store
            .write_candidate(dir.as_ref(), &key, &image(), None, &strict_policy())
            .expect("write unapproved fixture directly");
        let unapproved = compared(
            evaluate_capture(ThemeMode::Light, Some(facts(4, 3)), &image(), &store)
                .expect("unapproved comparison"),
        );
        assert_eq!(unapproved.report.verdict, GoldenVerdict::Blocked);
        assert_eq!(unapproved.report.reason, "baseline_unapproved");

        let empty_dir = TempDir::new("al464-empty-comparison");
        let empty_staging = TempDir::new("al464-empty-comparison-staging");
        let empty_store = BaselineStore::new(empty_dir.to_path_buf());
        let masked = DiffPolicy {
            channel_tolerance: ChannelTolerance::uniform(0),
            mask: vec![ruviform_ui_test::golden::MaskRect {
                x: 0,
                y: 0,
                width: 4,
                height: 3,
            }],
        };
        approve(&empty_store, &empty_staging, &key, &image(), &masked);
        let empty = compared(
            evaluate_capture(ThemeMode::Light, Some(facts(4, 3)), &image(), &empty_store)
                .expect("empty comparison"),
        );
        assert_eq!(empty.report.verdict, GoldenVerdict::Blocked);
        assert_eq!(empty.report.reason, "empty_comparison");
    }

    #[test]
    fn dimension_and_scale_invalid_capture_facts_fail_before_comparison() {
        let dir = TempDir::new("al464-invalid-meta");
        let store = BaselineStore::new(dir.join("store"));

        for meta in [
            None,
            Some(FrameFacts {
                width: 5,
                ..facts(4, 3)
            }),
            Some(FrameFacts {
                scale_factor: 0.0,
                ..facts(4, 3)
            }),
            Some(FrameFacts {
                scale_factor: f64::NAN,
                ..facts(4, 3)
            }),
            Some(FrameFacts {
                width: 0,
                ..facts(4, 3)
            }),
        ] {
            let result = evaluate_capture(ThemeMode::Light, meta, &image(), &store)
                .expect("validation result");
            assert!(
                matches!(result, CaptureEvaluation::Fail { .. }),
                "meta {meta:?} must fail validation"
            );
        }
        assert!(
            !dir.join("store").exists(),
            "invalid captures must not be compared or saved"
        );
    }

    #[test]
    fn screen_fallback_and_unknown_backends_are_unsupported_and_unsaved() {
        let dir = TempDir::new("al464-backend-rejection");
        let store = BaselineStore::new(dir.join("store"));
        for meta in [
            FrameFacts {
                backend: BITBLT_SCREEN_BACKEND,
                scope: CaptureScope::ScreenFallback,
                ..facts(4, 3)
            },
            FrameFacts {
                scope: CaptureScope::ScreenFallback,
                ..facts(4, 3)
            },
            FrameFacts {
                backend: "unknown-backend",
                scope: CaptureScope::Unknown,
                ..facts(4, 3)
            },
        ] {
            let result = evaluate_capture(ThemeMode::Light, Some(meta), &image(), &store)
                .expect("backend validation");
            assert!(
                matches!(result, CaptureEvaluation::Unsupported { .. }),
                "backend {} must be unsupported",
                meta.backend
            );
        }
        assert!(
            !dir.join("store").exists(),
            "rejected backends must not write baselines"
        );
    }

    fn write_approval_candidate(
        staging: &Path,
        baseline_root: &Path,
        key: &GoldenKey,
        tool_revision: Option<&str>,
        policy: &DiffPolicy,
    ) {
        let mut capture_environment = environment(facts(4, 3));
        capture_environment.tool_revision = tool_revision.map(str::to_string);
        BaselineStore::new(baseline_root)
            .write_candidate(staging, key, &image(), Some(&capture_environment), policy)
            .expect("write approval fixture candidate");
    }

    #[test]
    fn approval_lane_promotes_store_valid_current_candidate_with_operator_metadata() {
        let dir = TempDir::new("al464-approval-success");
        let staging = TempDir::new("al464-approval-success-staging");
        let baseline_root = dir.join("baseline");
        let key = key_for_mode(ThemeMode::Light, 1.0);
        write_approval_candidate(
            staging.as_ref(),
            &baseline_root,
            &key,
            Some("current-sha"),
            &strict_policy(),
        );
        let approval = BaselineApproval {
            approved_by: "operator-name".to_string(),
            note: Some("visual review reference".to_string()),
        };

        let baseline_png = promote_staged_candidate(
            staging.as_ref(),
            &baseline_root,
            ThemeMode::Light,
            approval.clone(),
            "current-sha",
        )
        .expect("promote current candidate");
        assert!(baseline_png.exists());
        let persisted = BaselineStore::new(&baseline_root)
            .read(&key)
            .expect("read promoted baseline")
            .expect("promoted baseline exists");
        assert_eq!(persisted.sidecar.approval, Some(approval));
        assert_eq!(persisted.sidecar.policy, strict_policy());
        assert_eq!(persisted.image.pixels(), image().pixels());
    }

    #[test]
    fn approval_lane_rejects_missing_or_stale_repo_sha_without_promoting() {
        for (tool_revision, expected) in [
            (None, "lacks the capture checkout repo_sha"),
            (Some("old-sha"), "stale staged candidate repo_sha"),
        ] {
            let dir = TempDir::new("al464-approval-stale");
            let staging = TempDir::new("al464-approval-stale-staging");
            let baseline_root = dir.join("baseline");
            let key = key_for_mode(ThemeMode::Dark, 1.0);
            write_approval_candidate(
                staging.as_ref(),
                &baseline_root,
                &key,
                tool_revision,
                &strict_policy(),
            );
            let error = promote_staged_candidate(
                staging.as_ref(),
                &baseline_root,
                ThemeMode::Dark,
                BaselineApproval {
                    approved_by: "operator-name".to_string(),
                    note: None,
                },
                "current-sha",
            )
            .expect_err("missing or stale repo_sha must be rejected");
            assert!(
                error.contains(expected),
                "expected {expected:?}, got {error:?}"
            );
            assert!(
                !BaselineStore::new(&baseline_root).paths(&key).0.exists(),
                "rejected candidate must not become a baseline"
            );
        }
    }

    #[test]
    fn approval_lane_rejects_relaxed_policy_and_empty_operator() {
        let dir = TempDir::new("al464-approval-policy");
        let staging = TempDir::new("al464-approval-policy-staging");
        let baseline_root = dir.join("baseline");
        let key = key_for_mode(ThemeMode::Light, 1.0);
        let relaxed = DiffPolicy {
            channel_tolerance: ChannelTolerance::uniform(1),
            mask: Vec::new(),
        };
        write_approval_candidate(
            staging.as_ref(),
            &baseline_root,
            &key,
            Some("current-sha"),
            &relaxed,
        );
        let error = promote_staged_candidate(
            staging.as_ref(),
            &baseline_root,
            ThemeMode::Light,
            BaselineApproval {
                approved_by: "operator-name".to_string(),
                note: None,
            },
            "current-sha",
        )
        .expect_err("relaxed policy must be rejected");
        assert!(error.contains("strict zero-tolerance policy"));

        let error = promote_staged_candidate(
            staging.as_ref(),
            &baseline_root,
            ThemeMode::Light,
            BaselineApproval {
                approved_by: "  ".to_string(),
                note: None,
            },
            "current-sha",
        )
        .expect_err("empty operator identity must be rejected");
        assert!(error.contains(APPROVED_BY_ENV));
        assert!(
            !BaselineStore::new(&baseline_root).paths(&key).0.exists(),
            "rejected candidates must not become baselines"
        );
    }
}
