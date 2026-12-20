//! Issue #464: 固定 Source fixture の実画面 pixel を製品 light/dark theme で
//! golden 比較する interactive Windows lane。
//!
//! 通常の `cargo test` では実画面 test は ignored のまま。live path は
//! `AL_THEME_SOURCE_LIVE=1` と `AL_THEME_SOURCE_MODE=light|dark` の両方が
//! 厳密に指定された場合だけ開く。user preferences・個人 file・物理
//! mouse/keyboard 入力は使わず、window capture と比較だけを行う。

#![cfg(feature = "gpui-real")]

mod common;

use std::path::PathBuf;

use al_gui::theme;
use al_gui::view::screen::WAVEFORM_KEY;
use common::scenario::{al_scenario_report, al_view, source_spec};
use common::theme_source::*;
use common::{FRAMES, GAP, SAMPLE_RATE};
use ruviform_ui::WindowSpec;
use ruviform_ui::view::{AttachEpochAllocator, ComponentKey, ViewHost};
use ruviform_ui_gpui::{RealOsGuiTest, RealWindowMount, RealWindowOptions, ViewMount};
use ruviform_ui_test::golden::{
    BaselineStore, EnvironmentMeta, GoldenError, GoldenKey, GoldenVerdict, RgbaImage,
};
use ruviform_ui_test::{
    CaptureOutcome, CaseId, RunId, ScenarioCapability, ScenarioDriver, ScenarioId, ScenarioReport,
    ScenarioVerdict, SemanticGuiTest, TargetQuery, VisualGuiTest, record_golden_step,
};
use serde_json::json;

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

#[test]
#[ignore = "interactive Windows desktop only"]
fn theme_source_real_comparison() {
    let mode = strict_live_mode();
    let report = live_report(mode);
    let path = write_live_report(&report, mode);
    require_scenario_pass(report.verdict)
        .unwrap_or_else(|error| panic!("{error}; report: {}", path.display()));
}
