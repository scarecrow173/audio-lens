//! 実 OS scenario catalog の fail-closed contract test。
//!
//! 以前は `gpui-real` feature 有効時だけ compile される bin 実行 test が
//! catalog pin を持ち、canonical lane のどこでも実行されなかった。
//! catalog の正本は `tests/common/scenario_catalog.rs` に集約し、
//! この file は feature なしの canonical test lane で件数・id・
//! required capability を独立に pin する。bin 側の JSONL 形状と
//! report/catalog 一致は `al-gui-real-scenario --blocked-probe` が
//! 実行時に自己検査する。

#[path = "common/scenario_catalog.rs"]
mod scenario_catalog;

use scenario_catalog::{EXPECTED_SCENARIO_CASE_COUNT, SCENARIO_CATALOG};

/// catalog case 数の独立 pin。shared catalog 側の定数を写さず、
/// ここでは literal を残して片方だけの編集を検出する。
const EXPECTED_CASES: usize = 11;

#[test]
fn catalog_case_count_matches_pinned_expectation() {
    assert_eq!(EXPECTED_SCENARIO_CASE_COUNT, EXPECTED_CASES);
    assert_eq!(SCENARIO_CATALOG.len(), EXPECTED_CASES);
}

#[test]
fn case_catalog_ids_are_stable() {
    let cases: Vec<(&str, &str)> = SCENARIO_CATALOG
        .iter()
        .map(|case| (case.scenario, case.case))
        .collect();
    assert_eq!(
        cases,
        vec![
            ("al.desktop.jobs", "job-select-resume"),
            ("al.source.seek", "seek-commit"),
            ("al.dataset.workspace", "workspace-tabs"),
            ("al.real-os.input", "os-input-preflight"),
            ("al.real-os.pointer", "seek-pointer-click"),
            ("al.real-os.keyboard", "seek-key-end"),
            ("al.real-os.job_create", "text-entry-run"),
            ("al.real-os.job_create", "ime-typed-composition"),
            ("al.real-os.visual", "capture-frame-desktop"),
            ("al.real-os.visual", "capture-frame-source"),
            ("al.real-os.window", "close-veto-approve"),
        ]
    );
}

#[test]
fn case_catalog_required_capabilities_are_stable() {
    let required: Vec<(&str, &str, &[&str])> = SCENARIO_CATALOG
        .iter()
        .map(|case| (case.scenario, case.case, case.required))
        .collect();
    assert_eq!(
        required,
        vec![
            (
                "al.desktop.jobs",
                "job-select-resume",
                &["SemanticAction"][..]
            ),
            ("al.source.seek", "seek-commit", &["SemanticAction"][..]),
            (
                "al.dataset.workspace",
                "workspace-tabs",
                &["SemanticAction"][..]
            ),
            (
                "al.real-os.input",
                "os-input-preflight",
                &["RealOsPointerOrKeyboard"][..]
            ),
            (
                "al.real-os.pointer",
                "seek-pointer-click",
                &["RealOsPointerOrKeyboard"][..]
            ),
            (
                "al.real-os.keyboard",
                "seek-key-end",
                &["RealOsPointerOrKeyboard"][..]
            ),
            (
                "al.real-os.job_create",
                "text-entry-run",
                &["RealOsPointerOrKeyboard"][..]
            ),
            (
                "al.real-os.job_create",
                "ime-typed-composition",
                &["RealOsPointerOrKeyboard", "Ime"][..]
            ),
            (
                "al.real-os.visual",
                "capture-frame-desktop",
                &["VisualCapture"][..]
            ),
            (
                "al.real-os.visual",
                "capture-frame-source",
                &["VisualCapture"][..]
            ),
            ("al.real-os.window", "close-veto-approve", &[][..]),
        ]
    );
}

#[test]
fn case_catalog_lane_filters_are_stable() {
    let filters: Vec<(&str, &str, Option<&str>, Option<&str>)> = SCENARIO_CATALOG
        .iter()
        .map(|case| (case.scenario, case.case, case.fake_filter, case.gpui_filter))
        .collect();
    assert_eq!(
        filters,
        vec![
            (
                "al.desktop.jobs",
                "job-select-resume",
                Some("fake_desktop_jobs"),
                Some("gpui_desktop_jobs")
            ),
            (
                "al.source.seek",
                "seek-commit",
                Some("fake_source_seek"),
                Some("gpui_and_fake_run_the_same_scenarios")
            ),
            (
                "al.dataset.workspace",
                "workspace-tabs",
                Some("fake_dataset_workspace"),
                Some("gpui_dataset_workspace")
            ),
            ("al.real-os.input", "os-input-preflight", None, None),
            ("al.real-os.pointer", "seek-pointer-click", None, None),
            ("al.real-os.keyboard", "seek-key-end", None, None),
            ("al.real-os.job_create", "text-entry-run", None, None),
            ("al.real-os.job_create", "ime-typed-composition", None, None),
            ("al.real-os.visual", "capture-frame-desktop", None, None),
            ("al.real-os.visual", "capture-frame-source", None, None),
            ("al.real-os.window", "close-veto-approve", None, None),
        ]
    );
}

#[test]
fn catalog_ids_are_unique_and_window_close_remains_last() {
    let mut ids = std::collections::BTreeSet::new();
    for case in SCENARIO_CATALOG {
        assert!(!case.scenario.is_empty());
        assert!(!case.case.is_empty());
        assert!(
            ids.insert((case.scenario, case.case)),
            "duplicate catalog id {}/{}",
            case.scenario,
            case.case
        );
    }
    let last = SCENARIO_CATALOG.last().expect("catalog is not empty");
    assert_eq!(last.scenario, "al.real-os.window");
    assert_eq!(last.case, "close-veto-approve");
}
