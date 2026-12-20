//! Issue #464/#538: theme-source golden validation と approval promotion の
//! headless 回帰 test。実 window を必要としないため canonical `cargo test -p al-gui`
//! で実行し、live comparison / approval target とは分離する。

mod common;

use std::path::{Path, PathBuf};

use al_testkit::temp::TempDir;
use common::theme_source::*;
use ruviform_ui_test::ScenarioVerdict;
use ruviform_ui_test::golden::{
    BaselineApproval, BaselineStore, ChannelTolerance, DiffPolicy, GoldenComparison, GoldenKey,
    GoldenVerdict, RgbaImage,
};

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
        let error =
            require_scenario_pass(verdict).expect_err("non-pass verdicts must fail the live test");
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
        evaluate_capture(ThemeMode::Dark, Some(facts(4, 3)), &actual, &store).expect("comparison"),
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
        let result =
            evaluate_capture(ThemeMode::Light, meta, &image(), &store).expect("validation result");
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

fn overwrite_approval_candidate_with_changed_pixel(
    staging: &Path,
    baseline_root: &Path,
    key: &GoldenKey,
) {
    let mut capture_environment = environment(facts(4, 3));
    capture_environment.tool_revision = Some("current-sha".to_string());
    let mut altered = image();
    let mut pixel = altered.pixel(0, 0).expect("pixel");
    pixel[0] = pixel[0].wrapping_add(1);
    altered.set_pixel(0, 0, pixel);
    BaselineStore::new(baseline_root)
        .write_candidate(
            staging,
            key,
            &altered,
            Some(&capture_environment),
            &strict_policy(),
        )
        .expect("overwrite approval fixture candidate");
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
fn rollback_prestage_failure_leaves_existing_baseline_consistent() {
    let key = key_for_mode(ThemeMode::Light, 1.0);
    let previous_staging = TempDir::new("al538-prestage-failure-staging");
    let baseline_root = TempDir::new("al538-prestage-failure-root");
    let previous_image = RgbaImage::solid(4, 3, [1, 2, 3, 255]);
    let previous_approval = BaselineApproval {
        approved_by: "previous-operator".to_string(),
        note: Some("previous approved baseline".to_string()),
    };
    let baseline_store = BaselineStore::new(baseline_root.as_ref());
    baseline_store
        .write_candidate(
            previous_staging.as_ref(),
            &key,
            &previous_image,
            None,
            &strict_policy(),
        )
        .expect("write previous baseline candidate");
    baseline_store
        .promote(previous_staging.as_ref(), &key, &previous_approval)
        .expect("promote previous baseline");
    let (png_path, sidecar_path) = baseline_store.paths(&key);
    let original_png_bytes = std::fs::read(&png_path).expect("read original png");
    let original_sidecar_bytes = std::fs::read(&sidecar_path).expect("read original sidecar");
    let staging = TempDir::new("al538-prestage-failure-candidate");
    write_approval_candidate(
        staging.as_ref(),
        baseline_root.as_ref(),
        &key,
        Some("current-sha"),
        &strict_policy(),
    );
    let validated =
        validate_staged_candidate_for_promotion(staging.as_ref(), ThemeMode::Light, "current-sha")
            .expect("validate replacement candidate");
    overwrite_approval_candidate_with_changed_pixel(staging.as_ref(), baseline_root.as_ref(), &key);

    let mut writes = 0;
    let error = promote_validated_staged_candidate_with_rollback_writer(
        &validated,
        baseline_root.as_ref(),
        &BaselineApproval {
            approved_by: "new-operator".to_string(),
            note: None,
        },
        |path, bytes| {
            writes += 1;
            if path.to_string_lossy().contains("restore-sidecar") {
                Err("injected pre-publish staging failure".to_string())
            } else {
                std::fs::write(path, bytes)
                    .map_err(|error| format!("write staged png in test: {error}"))
            }
        },
    )
    .expect_err("injected staging failure must stop before publish");

    assert!(error.contains("prepare baseline rollback"));
    assert!(error.contains("injected pre-publish staging failure"));
    assert_eq!(writes, 2);
    assert_eq!(
        std::fs::read(&png_path).expect("read png after prestage failure"),
        original_png_bytes
    );
    assert_eq!(
        std::fs::read(&sidecar_path).expect("read sidecar after prestage failure"),
        original_sidecar_bytes
    );
    let persisted = baseline_store
        .read(&key)
        .expect("prestage failure must leave a readable baseline")
        .expect("baseline remains present");
    assert_eq!(persisted.image.pixels(), previous_image.pixels());
    assert_eq!(persisted.sidecar.approval, Some(previous_approval));
    let leftover_restore_files = std::fs::read_dir(png_path.parent().expect("key directory"))
        .expect("list key directory")
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains("rollback-restore-")
        })
        .count();
    assert_eq!(leftover_restore_files, 0);
}

#[test]
fn promoted_baseline_artifact_mismatch_is_rolled_back() {
    let key = key_for_mode(ThemeMode::Light, 1.0);
    let approval = BaselineApproval {
        approved_by: "operator-name".to_string(),
        note: None,
    };

    let staging = TempDir::new("al538-mismatch-no-baseline-staging");
    let baseline_root = TempDir::new("al538-mismatch-no-baseline-root");
    write_approval_candidate(
        staging.as_ref(),
        baseline_root.as_ref(),
        &key,
        Some("current-sha"),
        &strict_policy(),
    );
    let validated =
        validate_staged_candidate_for_promotion(staging.as_ref(), ThemeMode::Light, "current-sha")
            .expect("validate original candidate");
    overwrite_approval_candidate_with_changed_pixel(staging.as_ref(), baseline_root.as_ref(), &key);

    let error = promote_validated_staged_candidate(&validated, baseline_root.as_ref(), &approval)
        .expect_err("candidate replacement before promotion must be rejected");
    assert!(
        error.contains("pixels differ") && error.contains("rolled back"),
        "unexpected rollback error: {error}"
    );
    let (png_path, sidecar_path) = BaselineStore::new(baseline_root.as_ref()).paths(&key);
    assert!(!png_path.exists(), "mismatched png must not remain");
    assert!(!sidecar_path.exists(), "mismatched sidecar must not remain");

    let previous_staging = TempDir::new("al538-mismatch-previous-staging");
    let staging = TempDir::new("al538-mismatch-restore-staging");
    let baseline_root = TempDir::new("al538-mismatch-restore-root");
    let previous_image = RgbaImage::solid(4, 3, [1, 2, 3, 255]);
    let previous_approval = BaselineApproval {
        approved_by: "previous-operator".to_string(),
        note: Some("previous approved baseline".to_string()),
    };
    let baseline_store = BaselineStore::new(baseline_root.as_ref());
    baseline_store
        .write_candidate(
            previous_staging.as_ref(),
            &key,
            &previous_image,
            None,
            &strict_policy(),
        )
        .expect("write previous baseline candidate");
    baseline_store
        .promote(previous_staging.as_ref(), &key, &previous_approval)
        .expect("promote previous baseline");
    let (previous_png_path, previous_sidecar_path) = baseline_store.paths(&key);
    let previous_png_bytes = std::fs::read(&previous_png_path).expect("read previous png bytes");
    let previous_sidecar_bytes =
        std::fs::read(&previous_sidecar_path).expect("read previous sidecar bytes");
    write_approval_candidate(
        staging.as_ref(),
        baseline_root.as_ref(),
        &key,
        Some("current-sha"),
        &strict_policy(),
    );
    let validated =
        validate_staged_candidate_for_promotion(staging.as_ref(), ThemeMode::Light, "current-sha")
            .expect("validate replacement candidate");
    overwrite_approval_candidate_with_changed_pixel(staging.as_ref(), baseline_root.as_ref(), &key);

    let error = promote_validated_staged_candidate(&validated, baseline_root.as_ref(), &approval)
        .expect_err("candidate replacement before promotion must be rejected");
    assert!(
        error.contains("pixels differ") && error.contains("rolled back"),
        "unexpected rollback error: {error}"
    );
    let restored = baseline_store
        .read(&key)
        .expect("read rolled-back baseline")
        .expect("previous baseline is restored");
    assert_eq!(restored.image.pixels(), previous_image.pixels());
    assert_eq!(restored.sidecar.approval, Some(previous_approval));
    // Byte equality on both artifacts is the mutation discrimination: a no-op
    // rollback or a rollback that restores only png or only sidecar cannot pass.
    assert_eq!(
        std::fs::read(&previous_png_path).expect("read rolled-back png bytes"),
        previous_png_bytes
    );
    assert_eq!(
        std::fs::read(&previous_sidecar_path).expect("read rolled-back sidecar bytes"),
        previous_sidecar_bytes
    );
}
