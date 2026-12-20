//! 実 OS scenario lane の canonical catalog。
//!
//! この file は `al-gui-real-scenario` bin と `al-ctl` が両方とも
//! compile 時に取り込む single source。catalog 自体を別 crate へ
//! 静的複写してはいけない。id・件数の独立 oracle は
//! `crates/al-gui/tests/scenario_real.rs` が pin し、bin は実行時に
//! この表と report の一致を fail-closed で検査する。

/// catalog 1 件。`required` は al-ctl の headless boundary を保つため
/// string 表現にし、al-gui 側で `ScenarioCapability` へ写像する。
#[derive(Debug, Clone, Copy)]
pub struct ScenarioCatalogCase {
    pub scenario: &'static str,
    pub case: &'static str,
    /// `tests/scenario.rs`(fake lane)内の test 名 filter。
    /// `None` は fake lane で走らない(real-os 専用 case)。
    pub fake_filter: Option<&'static str>,
    /// `tests/scenario_gpui.rs`(gpui lane)内の test 名 filter。
    pub gpui_filter: Option<&'static str>,
    /// `ruviform_ui_test::ScenarioCapability` variant 名。
    pub required: &'static [&'static str],
}

/// catalog 契約が期待する case 数。catalog へ case を足す・外すときは
/// この値と独立 oracle (`scenario_real.rs`) を同時に更新する。
pub const EXPECTED_SCENARIO_CASE_COUNT: usize = 11;

/// 実行順の catalog。window を破棄する close case は必ず最後。
/// lane の live 実行・blocked-probe・al-ctl 表示が同じ順序を使う。
pub const SCENARIO_CATALOG: &[ScenarioCatalogCase] = &[
    ScenarioCatalogCase {
        scenario: "al.desktop.jobs",
        case: "job-select-resume",
        fake_filter: Some("fake_desktop_jobs"),
        gpui_filter: Some("gpui_desktop_jobs"),
        required: &["SemanticAction"],
    },
    ScenarioCatalogCase {
        scenario: "al.source.seek",
        case: "seek-commit",
        fake_filter: Some("fake_source_seek"),
        gpui_filter: Some("gpui_and_fake_run_the_same_scenarios"),
        required: &["SemanticAction"],
    },
    ScenarioCatalogCase {
        scenario: "al.dataset.workspace",
        case: "workspace-tabs",
        fake_filter: Some("fake_dataset_workspace"),
        gpui_filter: Some("gpui_dataset_workspace"),
        required: &["SemanticAction"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.input",
        case: "os-input-preflight",
        fake_filter: None,
        gpui_filter: None,
        required: &["RealOsPointerOrKeyboard"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.pointer",
        case: "seek-pointer-click",
        fake_filter: None,
        gpui_filter: None,
        required: &["RealOsPointerOrKeyboard"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.keyboard",
        case: "seek-key-end",
        fake_filter: None,
        gpui_filter: None,
        required: &["RealOsPointerOrKeyboard"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.job_create",
        case: "text-entry-run",
        fake_filter: None,
        gpui_filter: None,
        required: &["RealOsPointerOrKeyboard"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.job_create",
        case: "ime-typed-composition",
        fake_filter: None,
        gpui_filter: None,
        required: &["RealOsPointerOrKeyboard", "Ime"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.visual",
        case: "capture-frame-desktop",
        fake_filter: None,
        gpui_filter: None,
        required: &["VisualCapture"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.visual",
        case: "capture-frame-source",
        fake_filter: None,
        gpui_filter: None,
        required: &["VisualCapture"],
    },
    ScenarioCatalogCase {
        scenario: "al.real-os.window",
        case: "close-veto-approve",
        fake_filter: None,
        gpui_filter: None,
        required: &[],
    },
];
