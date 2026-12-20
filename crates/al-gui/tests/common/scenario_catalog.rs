//! scenario lane の canonical catalog と共有 ID。
//!
//! この file は `al-gui-real-scenario` bin と `al-ctl` が両方とも
//! compile 時に取り込む single source。catalog 自体や ID を別 crate・
//! 別 module へ静的複写してはいけない。fake/gpui lane の証拠 report も
//! ここに定義した ID を使う。id・件数の独立 oracle は
//! `crates/al-gui/tests/scenario_real.rs` が pin し、
//! bin は実行時にこの表と report の一致を fail-closed で検査する。

/// AL product namespace の共有 scenario/case ID。
/// driver-neutral scenario 3 件は fake/gpui lane と real-os lane の
/// 両方で同じ ID を使うため、catalog literal へ埋め込まずここで定義する。
pub const SCENARIO_DESKTOP_JOBS: &str = "al.desktop.jobs";
pub const CASE_JOB_SELECT_RESUME: &str = "job-select-resume";
pub const SCENARIO_SOURCE_SEEK: &str = "al.source.seek";
pub const CASE_SEEK_COMMIT: &str = "seek-commit";
pub const SCENARIO_DATASET_WORKSPACE: &str = "al.dataset.workspace";
pub const CASE_WORKSPACE_TABS: &str = "workspace-tabs";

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
        scenario: SCENARIO_DESKTOP_JOBS,
        case: CASE_JOB_SELECT_RESUME,
        fake_filter: Some("fake_desktop_jobs"),
        gpui_filter: Some("gpui_desktop_jobs"),
        required: &["SemanticAction"],
    },
    ScenarioCatalogCase {
        scenario: SCENARIO_SOURCE_SEEK,
        case: CASE_SEEK_COMMIT,
        fake_filter: Some("fake_source_seek"),
        gpui_filter: Some("gpui_and_fake_run_the_same_scenarios"),
        required: &["SemanticAction"],
    },
    ScenarioCatalogCase {
        scenario: SCENARIO_DATASET_WORKSPACE,
        case: CASE_WORKSPACE_TABS,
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
