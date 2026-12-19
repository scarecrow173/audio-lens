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

use al_gui::theme;
use al_gui::view::screen::WAVEFORM_KEY;
use al_testkit::temp::TempDir;
use common::scenario::{al_scenario_report, al_view, source_spec};
use common::theme_source::*;
use common::{FRAMES, GAP, SAMPLE_RATE};
use ruviform_ui::WindowSpec;
use ruviform_ui::view::{AttachEpochAllocator, ComponentKey, ViewHost};
use ruviform_ui_gpui::{RealOsGuiTest, RealWindowMount, RealWindowOptions, ViewMount};
use ruviform_ui_test::golden::{
    BaselineApproval, BaselineStore, ChannelTolerance, DiffPolicy, EnvironmentMeta,
    GoldenComparison, GoldenError, GoldenKey, GoldenVerdict, RgbaImage,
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

/// This lane is green only when the real-window scenario actually reached
/// and passed the golden comparison. `blocked`, `unsupported`, and `not_run`
/// are evidence-bearing negative outcomes, never a successful test outcome.
fn require_scenario_pass(verdict: ScenarioVerdict) -> Result<(), String> {
    match verdict {
        ScenarioVerdict::Pass => Ok(()),
        verdict => Err(format!(
            "theme source real comparison must reach exactly pass, got {}",
            verdict.as_str()
        )),
    }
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
    fn only_scenario_pass_is_a_green_test_outcome() {
        assert!(require_scenario_pass(ScenarioVerdict::Pass).is_ok());
        for verdict in [
            ScenarioVerdict::Fail,
            ScenarioVerdict::NotRun,
            ScenarioVerdict::Unsupported,
            ScenarioVerdict::Blocked,
        ] {
            let error = require_scenario_pass(verdict)
                .expect_err("non-pass verdicts must fail the live test");
            assert!(
                error.contains("exactly pass"),
                "unexpected error for {verdict:?}: {error}"
            );
        }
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

    fn clean_git_repo(name: &str) -> TempDir {
        let dir = TempDir::new(name);
        let output = std::process::Command::new("git")
            .arg("init")
            .current_dir(dir.as_ref())
            .output()
            .expect("run git init for a clean approval worktree");
        assert!(output.status.success(), "git init failed: {output:?}");
        dir
    }

    fn promote_for_test(
        staging: &Path,
        baseline_root: &Path,
        mode: ThemeMode,
        approval: BaselineApproval,
        expected_repo_sha: &str,
    ) -> Result<PathBuf, String> {
        let worktree = clean_git_repo("al464-approval-clean-worktree");
        promote_staged_candidate_in_worktree(
            staging,
            baseline_root,
            mode,
            approval,
            expected_repo_sha,
            worktree.as_ref(),
        )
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

        let baseline_png = promote_for_test(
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
        let candidate = BaselineStore::new(staging.as_ref())
            .read(&key)
            .expect("re-read staged candidate")
            .expect("staged candidate remains available");
        promoted_baseline_matches_candidate(&candidate, &persisted)
            .expect("promotion must preserve the validated artifact exactly");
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
            let error = promote_for_test(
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
        let error = promote_for_test(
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

        let error = promote_for_test(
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

    #[test]
    fn approval_lane_rejects_multiple_staged_candidates() {
        let dir = TempDir::new("al464-approval-multiple");
        let staging = TempDir::new("al464-approval-multiple-staging");
        let baseline_root = dir.join("baseline");
        for scale in [1.0, 2.0] {
            let key = key_for_mode(ThemeMode::Light, scale);
            write_approval_candidate(
                staging.as_ref(),
                &baseline_root,
                &key,
                Some("current-sha"),
                &strict_policy(),
            );
        }

        let error = promote_for_test(
            staging.as_ref(),
            &baseline_root,
            ThemeMode::Light,
            BaselineApproval {
                approved_by: "operator-name".to_string(),
                note: None,
            },
            "current-sha",
        )
        .expect_err("multiple staged candidates are ambiguous and must be rejected");
        assert!(
            error.contains("exactly one sidecar") && error.contains("found 2"),
            "unexpected ambiguity error: {error}"
        );
    }

    #[test]
    fn approval_lane_rejects_dirty_worktree_before_promoting() {
        let dir = TempDir::new("al464-approval-dirty");
        let staging = TempDir::new("al464-approval-dirty-staging");
        let baseline_root = dir.join("baseline");
        let key = key_for_mode(ThemeMode::Light, 1.0);
        write_approval_candidate(
            staging.as_ref(),
            &baseline_root,
            &key,
            Some("current-sha"),
            &strict_policy(),
        );
        let worktree = clean_git_repo("al464-approval-dirty-worktree");
        std::fs::write(worktree.join("uncommitted.txt"), "dirty").expect("write dirty file");

        let error = promote_staged_candidate_in_worktree(
            staging.as_ref(),
            &baseline_root,
            ThemeMode::Light,
            BaselineApproval {
                approved_by: "operator-name".to_string(),
                note: None,
            },
            "current-sha",
            worktree.as_ref(),
        )
        .expect_err("dirty worktree must be rejected");
        assert!(
            error.contains("approval requires a clean worktree"),
            "unexpected dirty-worktree error: {error}"
        );
        assert!(
            !BaselineStore::new(&baseline_root).paths(&key).0.exists(),
            "dirty-worktree rejection must happen before promotion"
        );
    }

    #[test]
    fn approval_lane_rejects_candidate_that_fails_structural_capture_validation() {
        let dir = TempDir::new("al464-approval-structure");
        let staging = TempDir::new("al464-approval-structure-staging");
        let baseline_root = dir.join("baseline");
        // The key says scale 2 but the capture environment says scale 1. Discovery
        // accepts the sidecar key, then the validate_capture-equivalent approval
        // condition must reject the internally inconsistent capture.
        let key = key_for_mode(ThemeMode::Light, 2.0);
        write_approval_candidate(
            staging.as_ref(),
            &baseline_root,
            &key,
            Some("current-sha"),
            &strict_policy(),
        );

        let error = promote_for_test(
            staging.as_ref(),
            &baseline_root,
            ThemeMode::Light,
            BaselineApproval {
                approved_by: "operator-name".to_string(),
                note: None,
            },
            "current-sha",
        )
        .expect_err("structurally inconsistent candidate must be rejected");
        assert!(
            error.contains("validation key mismatch") || error.contains("structural validation"),
            "unexpected structural validation error: {error}"
        );
        assert!(
            !BaselineStore::new(&baseline_root).paths(&key).0.exists(),
            "structurally invalid candidate must not become a baseline"
        );
    }

    #[test]
    fn promoted_baseline_artifact_mismatch_is_detected() {
        let staging = TempDir::new("al464-approval-artifact-mismatch");
        let baseline_root = TempDir::new("al464-approval-artifact-mismatch-root");
        let key = key_for_mode(ThemeMode::Light, 1.0);
        write_approval_candidate(
            staging.as_ref(),
            baseline_root.as_ref(),
            &key,
            Some("current-sha"),
            &strict_policy(),
        );
        let candidate = BaselineStore::new(staging.as_ref())
            .read(&key)
            .expect("read candidate")
            .expect("candidate exists");
        let mut altered = BaselineStore::new(staging.as_ref())
            .read(&key)
            .expect("read comparison fixture")
            .expect("candidate exists");
        let mut pixel = altered.image.pixel(0, 0).expect("pixel");
        pixel[0] = pixel[0].wrapping_add(1);
        altered.image.set_pixel(0, 0, pixel);

        let error = promoted_baseline_matches_candidate(&candidate, &altered)
            .expect_err("changed pixels must be detected");
        assert!(
            error.contains("pixels differ"),
            "unexpected artifact mismatch error: {error}"
        );
    }
}
