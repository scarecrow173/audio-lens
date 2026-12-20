//! ruviform#464 Step C / AL#127: driver-neutral `SemanticGuiTest`
//! scenario の GPUI adapter(`GpuiGuiTest`)採用検証。
//!
//! `tests/common/scenario.rs` の AL scenario を `GpuiGuiTest`
//! (`GpuiObserver` 経由、`gpui-test` feature)で実行し、Fake adapter
//! と同一契約が動くこと、能力宣言が `GpuiSimulated` として正直で
//! あること、実行不能項目が Unsupported/NotRun のままであることを
//! 検証する。`gpui::TestAppContext` 等の GPUI 型は adapter 内部に
//! 閉じ、scenario は contract 型だけを使う。

#![cfg(feature = "gpui-test")]

mod common;

use std::collections::BTreeSet;

use al_gui::command;
use al_gui::theme;
use al_gui::view::desktop::{RESUME_KEY, desktop_screen};
use al_gui::view::run_screen::{JOBS_KEY, STAGES_KEY};
use common::gpui_theme::{
    ProductThemeEvidence, ThemeFixture, ThemeMountEvidence, themed_view_mount,
    validate_light_dark_pair, validate_view_mount_theme,
};
use common::production::ProductionTimeline;
use common::scenario::{
    CASE_RESUME_REFERENCE, SCENARIO_DESKTOP_RESUME_REFERENCE, al_scenario_report, al_view,
    command_actions, dataset_workspace, dataset_workspace_cells, dataset_workspace_scenario,
    desktop_jobs_scenario, desktop_spec, production_timeline_scenario, resume_reference_fixture,
    resume_reference_scenario, source_seek_scenario, source_spec, validate_resume_reference,
};
use common::scenario_catalog::{
    CASE_JOB_SELECT_RESUME, CASE_SEEK_COMMIT, CASE_WORKSPACE_TABS, SCENARIO_DATASET_WORKSPACE,
    SCENARIO_DESKTOP_JOBS, SCENARIO_SOURCE_SEEK,
};
use ruviform_ui::behavior::CommandIntent;
use ruviform_ui::dock::ViewInstanceId;
use ruviform_ui::view::{AttachEpochAllocator, ComponentKey, ViewHost, ViewSpec};
use ruviform_ui::{LogicalSize, WindowId, WindowSpec};
use ruviform_ui_gpui::{AppearanceThemes, DrawnPlan, GpuiGuiTest, ViewDrawn};
use ruviform_ui_test::golden::{BaselineStore, GoldenKey, GoldenVerdict};
use ruviform_ui_test::{
    FakeGuiTest, GuiAction, ScenarioCapability, ScenarioDriver, ScenarioError, ScenarioTarget,
    ScenarioVerdict, SemanticGuiTest, TargetQuery, VisualGuiTest,
};
use serde_json::{Value, json};

/// AL の desktop 画面 spec を明示 fallback の GPUI window に mount する
/// (production の `mount_host` + `create_view_window` と同じ形)。
fn mount_gpui(gui: &mut GpuiGuiTest, spec: ViewSpec) -> WindowId {
    mount_gpui_with_window_spec_and_theme(
        gui,
        spec,
        WindowSpec::default(),
        ThemeFixture::ExplicitFallback,
    )
    .0
}

/// fixture で指定した製品 theme を注入して mount する。
/// 戻り値は window と mount 直前に検査した theme 証拠。
fn mount_gpui_with_theme(
    gui: &mut GpuiGuiTest,
    spec: ViewSpec,
    fixture: ThemeFixture,
) -> (WindowId, ThemeMountEvidence) {
    mount_gpui_with_window_spec_and_theme(gui, spec, WindowSpec::default(), fixture)
}

fn mount_gpui_with_window_spec_and_theme(
    gui: &mut GpuiGuiTest,
    spec: ViewSpec,
    window_spec: WindowSpec,
    fixture: ThemeFixture,
) -> (WindowId, ThemeMountEvidence) {
    let mut host = ViewHost::new(al_view(), AttachEpochAllocator::new().mint());
    host.mount(spec).expect("mount");
    host.drain_events();
    let mount = themed_view_mount(host, fixture);
    let evidence = validate_view_mount_theme(&mount, fixture).expect("theme mount oracle");
    let window = gui
        .observer_mut()
        .driver_mut()
        .create_view_window(&window_spec, mount)
        .expect("create_view_window");
    gui.settle().expect("settle mount");
    (window, evidence)
}

/// isolated Resume を固定した論理 viewport 320×200 の GPUI test window
/// に mount する。semantic invoke は hit-test ではないが、window 条件を
/// 環境依存の既定値へ逃がさない。Fake は layout を持たず、この固定
/// 条件は GPUI window にだけ適用する。
fn mount_gpui_isolated_resume(gui: &mut GpuiGuiTest, spec: ViewSpec) -> WindowId {
    let window_spec = WindowSpec {
        logical_size: LogicalSize::new(320, 200),
        ..WindowSpec::default()
    };
    mount_gpui_with_window_spec_and_theme(gui, spec, window_spec, ThemeFixture::ExplicitFallback).0
}

#[test]
fn gpui_appearance_mount_product_update_keeps_window_and_host_identity() {
    let (_dir, spec, _job_id) = desktop_spec();
    let mut gui = GpuiGuiTest::new();
    let mut host = ViewHost::new(al_view(), AttachEpochAllocator::new().mint());
    host.mount(spec).expect("mount");
    host.drain_events();
    let window = gui
        .observer_mut()
        .driver_mut()
        .create_appearance_view_window(
            &WindowSpec::default(),
            host,
            AppearanceThemes {
                light: theme::resolve("light").expect("light theme"),
                dark: theme::resolve("dark").expect("dark theme"),
            },
        )
        .expect("create appearance window");
    gui.settle().expect("settle appearance mount");
    let before = gui
        .observer()
        .observe(window)
        .expect("appearance mount observation");

    gui.observer_mut()
        .driver_mut()
        .update_view(window, desktop_screen(None, None))
        .expect("product update");
    gui.settle().expect("settle product update");
    let after = gui
        .observer()
        .observe(window)
        .expect("updated appearance observation");

    assert_eq!(after.window, window);
    assert_eq!(after.view, before.view);
    assert_eq!(after.attach_epoch, before.attach_epoch);
    assert_eq!(after.generation, before.generation);
}

#[test]
fn gpui_resume_reference_scenario_passes_the_same_al_oracle() {
    let fixture = resume_reference_fixture().expect("resume fixture");
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui_isolated_resume(&mut gui, fixture.isolated.clone());

    let outcome = resume_reference_scenario(&mut gui, window).expect("resume reference scenario");
    let evidence = validate_resume_reference(
        &fixture.job_id,
        &outcome.intents,
        &outcome.snapshot,
        &outcome.trailing_intents,
    )
    .expect("resume reference oracle");

    let mut report = al_scenario_report(
        &gui,
        "run-gpui-resume-reference",
        SCENARIO_DESKTOP_RESUME_REFERENCE,
        CASE_RESUME_REFERENCE,
    );
    report.targets = vec![outcome.target];
    report.expected = Some(json!({
        "intent_count": 1,
        "expect_receipt": true,
        "kind": "action",
        "control_id": RESUME_KEY,
        "target": command::JOB_TARGET,
        "action": command::ACTION_RESUME,
        "params": { "job_id": fixture.job_id.as_str() },
        "mounted": true,
        "phase": "pending",
        "trailing_intents": 0,
    }));
    report.observed = Some(evidence);
    report.evidence = vec!["crates/al-gui/tests/scenario_gpui.rs".to_string()];
    report.verdict = ScenarioVerdict::Pass;

    assert_eq!(report.driver, ScenarioDriver::GpuiSimulated);
    assert_eq!(report.verdict, ScenarioVerdict::Pass);
    assert_eq!(report.verdict.lane_status(), "pass");
}

#[test]
fn gpui_resume_reference_update_replaces_job_id_without_stale_generation() {
    let first = resume_reference_fixture().expect("first resume fixture");
    let second = resume_reference_fixture().expect("second resume fixture");
    assert_ne!(
        first.job_id, second.job_id,
        "independent fixtures must mint distinct persistent job ids"
    );
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui_isolated_resume(&mut gui, first.isolated.clone());

    let first_outcome =
        resume_reference_scenario(&mut gui, window).expect("first resume reference");
    validate_resume_reference(
        &first.job_id,
        &first_outcome.intents,
        &first_outcome.snapshot,
        &first_outcome.trailing_intents,
    )
    .expect("first resume oracle");

    gui.observer_mut()
        .driver_mut()
        .update_view(window, second.isolated.clone())
        .expect("update isolated resume");
    gui.settle().expect("settle update");
    let second_outcome =
        resume_reference_scenario(&mut gui, window).expect("updated resume reference");
    validate_resume_reference(
        &second.job_id,
        &second_outcome.intents,
        &second_outcome.snapshot,
        &second_outcome.trailing_intents,
    )
    .expect("updated resume oracle");

    assert_eq!(
        second_outcome.target.generation, first_outcome.target.generation,
        "plain spec update must not invalidate the mounted generation"
    );
    assert_eq!(
        second_outcome.target.attach_epoch,
        first_outcome.target.attach_epoch
    );
}

#[test]
fn gpui_resume_reference_rejects_stale_target_after_detach() {
    let fixture = resume_reference_fixture().expect("resume fixture");
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui_isolated_resume(&mut gui, fixture.isolated.clone());
    let key = ComponentKey::from(RESUME_KEY);
    let target = gui
        .resolve_target(&TargetQuery::new(window, al_view()).component(key.clone()))
        .expect("resolve resume target");

    gui.detach_view(window, "test-detach").expect("detach");
    let error = gui
        .perform(&target, GuiAction::Invoke { key })
        .expect_err("stale target must be rejected");
    assert!(
        matches!(
            error,
            ScenarioError::StaleEpoch { .. } | ScenarioError::StaleGeneration { .. }
        ),
        "stale target error: {error:?}"
    );
    gui.settle().expect("settle stale rejection");
    assert!(
        gui.drain_intents().is_empty(),
        "stale target must not start a resume intent"
    );
}

type CommandAction = (String, String, Option<Value>);

fn without_variable_job_ids(actions: &[CommandAction]) -> Vec<CommandAction> {
    actions
        .iter()
        .map(|(target, action, params)| {
            let params = params.as_ref().map(|value| {
                let mut value = value.clone();
                if action == command::ACTION_RESUME
                    && let Some(object) = value.as_object_mut()
                {
                    object.insert("job_id".to_string(), json!("<fixture-job-id>"));
                }
                value
            });
            (target.clone(), action.clone(), params)
        })
        .collect()
}

/// `ViewDrawn` の安定 projection。paint 順の (component key, plan) を
/// 並べ、fixture 可変値(job id / input id / tempdir path)だけを
/// placeholder へ正規化する。window id・epoch は plan に現れず、
/// 数値 payload・固定テキスト・plan kind はそのまま比較対象に残す。
/// redactions は長い文字列から先に適用する(部分一致の潰し合い防止)。
type DrawnProjection = Vec<(String, String)>;

/// stages table の duration_ms column だけを `<variable-number>` へ
/// 正規化した Table projection。duration は壁時計依存で fixture 間に
/// 再現しない可変値。それ以外の column・他の component の digit-only
/// cell は一切正規化せず、そのまま比較対象に残す。column は header 名
/// `duration_ms` で特定し、component key `stages` の table に限定する。
fn table_projection(key: &str, header: &[String], rows: &[Vec<Option<String>>]) -> String {
    let duration_columns: Vec<usize> = if key == STAGES_KEY {
        header
            .iter()
            .enumerate()
            .filter(|(_, column)| column.as_str() == "duration_ms")
            .map(|(index, _)| index)
            .collect()
    } else {
        Vec::new()
    };
    let cell = |index: usize, cell: &Option<String>| match cell {
        Some(text)
            if duration_columns.contains(&index)
                && !text.is_empty()
                && text.bytes().all(|b| b.is_ascii_digit()) =>
        {
            "Some(\"<variable-number>\")".to_string()
        }
        other => format!("{other:?}"),
    };
    let rows = rows
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(index, c)| cell(index, c))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .collect::<Vec<_>>()
        .join("], [");
    format!("Table {{ header: {header:?}, rows: [[{rows}]] }}")
}

fn plan_projection(key: &str, plan: &DrawnPlan) -> String {
    match plan {
        DrawnPlan::Table { header, rows } => table_projection(key, header, rows),
        other => format!("{other:?}"),
    }
}

fn drawn_plan_projection(drawn: &ViewDrawn, redactions: &[(String, String)]) -> DrawnProjection {
    let mut ordered: Vec<&(String, String)> = redactions.iter().collect();
    ordered.sort_by_key(|(variable, _)| std::cmp::Reverse(variable.len()));
    drawn
        .components
        .iter()
        .map(|component| {
            let mut plan = plan_projection(&component.key.0, &component.plan);
            for (variable, placeholder) in &ordered {
                plan = plan.replace(variable.as_str(), placeholder.as_str());
            }
            (component.key.0.clone(), plan)
        })
        .collect()
}

fn capture_drawn_projection(
    gui: &GpuiGuiTest,
    window: WindowId,
    redactions: &[(String, String)],
    fixture: ThemeFixture,
) -> DrawnProjection {
    let drawn = gui
        .observer()
        .drawn(window)
        .expect("drawn view after scenario");
    let projection = drawn_plan_projection(&drawn, redactions);
    assert!(
        !projection.is_empty(),
        "drawn plan projection must not be empty for {fixture:?}"
    );
    for (variable, _) in redactions {
        assert!(
            !projection.iter().any(|(_, plan)| plan.contains(variable)),
            "unredacted fixture value remains in projection for {fixture:?}: {variable}"
        );
    }
    projection
}

struct DesktopJobsThemedRun {
    theme: ProductThemeEvidence,
    selected: Option<usize>,
    actions: Vec<CommandAction>,
    drawn: DrawnProjection,
}

fn run_desktop_jobs_with_theme(fixture: ThemeFixture) -> DesktopJobsThemedRun {
    let (dir, spec, job_id) = desktop_spec();
    let mut gui = GpuiGuiTest::new();
    let (window, mount_evidence) = mount_gpui_with_theme(&mut gui, spec, fixture);
    let outcome = desktop_jobs_scenario(&mut gui, window).expect("desktop jobs scenario");
    let actions = command_actions(&outcome.intents);
    let redactions = [
        (dir.display().to_string(), "<fixture-dir>".to_string()),
        (job_id.as_str().to_string(), "<fixture-job-id>".to_string()),
    ];
    let drawn = capture_drawn_projection(&gui, window, &redactions, fixture);

    assert_eq!(outcome.jobs_selected, Some(0));
    assert_eq!(
        actions,
        vec![
            (
                command::JOB_TARGET.to_string(),
                command::ACTION_SELECT.to_string(),
                Some(json!({ "row": 0 })),
            ),
            (
                command::DESKTOP_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 1 })),
            ),
            (
                command::JOB_TARGET.to_string(),
                command::ACTION_RESUME.to_string(),
                Some(json!({ "job_id": job_id.as_str() })),
            ),
        ],
        "select → tab-select → resume intents for {fixture:?}"
    );

    DesktopJobsThemedRun {
        theme: mount_evidence.product().clone(),
        selected: outcome.jobs_selected,
        actions,
        drawn,
    }
}

#[test]
fn gpui_desktop_jobs_match_across_product_light_and_dark() {
    let light = run_desktop_jobs_with_theme(ThemeFixture::Light);
    let dark = run_desktop_jobs_with_theme(ThemeFixture::Dark);

    validate_light_dark_pair(&light.theme, &dark.theme).expect("light/dark theme oracle");
    assert_eq!(light.selected, dark.selected);
    assert_eq!(
        without_variable_job_ids(&light.actions),
        without_variable_job_ids(&dark.actions),
        "theme must not change target/action/params outside the fixture job id"
    );
    assert_eq!(
        light.drawn, dark.drawn,
        "theme must not change the desktop jobs drawn plan"
    );
}

#[test]
fn gpui_desktop_jobs_drawn_projection_detects_plan_mutation() {
    let light = run_desktop_jobs_with_theme(ThemeFixture::Light);
    let mut mutated = light.drawn.clone();
    let (_, plan) = mutated
        .iter_mut()
        .find(|(_, plan)| plan.contains("Table"))
        .expect("desktop jobs drawn plan must include the stages table");
    *plan = plan.replacen("completed", "failed", 1);
    assert_ne!(
        light.drawn, mutated,
        "a substituted stage status must fail the cross-mode comparison"
    );

    let redacted = light
        .drawn
        .iter()
        .map(|(_, plan)| plan.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        redacted.contains("<fixture-job-id>"),
        "the drawn plan must carry the redacted job id: {redacted}"
    );
}

fn stage_rows(duration: &str) -> Vec<Vec<Option<String>>> {
    vec![vec![
        Some("ingest".to_string()),
        Some("completed".to_string()),
        Some(duration.to_string()),
        None,
    ]]
}

#[test]
fn table_projection_normalizes_only_the_stages_duration_column() {
    let header: Vec<String> = ["stage", "status", "duration_ms", "error"]
        .iter()
        .map(|s| s.to_string())
        .collect();

    let fast = table_projection(STAGES_KEY, &header, &stage_rows("45"));
    let slow = table_projection(STAGES_KEY, &header, &stage_rows("12345"));
    assert_eq!(
        fast, slow,
        "wall-clock duration_ms values must normalize away in the stages table"
    );
    assert!(
        fast.contains("<variable-number>"),
        "duration cell must carry the placeholder: {fast}"
    );

    let mut row = stage_rows("45");
    row[0][0] = Some("123".to_string());
    let digit_stage = table_projection(STAGES_KEY, &header, &row);
    assert!(
        digit_stage.contains("Some(\"123\")"),
        "a digit-only cell outside the duration column must not be normalized: {digit_stage}"
    );

    let other_key = table_projection("events", &header, &stage_rows("45"));
    assert!(
        other_key.contains("Some(\"45\")"),
        "a duration_ms column outside the stages table must not be normalized: {other_key}"
    );
}

#[test]
fn table_projection_detects_non_duration_digit_cell_mutation() {
    let header: Vec<String> = ["stage", "status", "duration_ms", "error"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut baseline = stage_rows("45");
    baseline[0][0] = Some("123".to_string());
    let mut mutated = baseline.clone();
    mutated[0][0] = Some("124".to_string());

    assert_ne!(
        table_projection(STAGES_KEY, &header, &baseline),
        table_projection(STAGES_KEY, &header, &mutated),
        "a one-digit change outside the duration column must change the projection"
    );
}

#[test]
fn gpui_product_theme_mount_validation_rejects_fallback_substitution() {
    let mut host = ViewHost::new(al_view(), AttachEpochAllocator::new().mint());
    host.mount(source_spec()).expect("mount");
    host.drain_events();
    let mut mount = themed_view_mount(host, ThemeFixture::Light);
    validate_view_mount_theme(&mount, ThemeFixture::Light).expect("valid product mount");

    mount.theme = None;
    let error = validate_view_mount_theme(&mount, ThemeFixture::Light)
        .expect_err("None must not pass as a product theme");
    assert!(
        error.contains("missing its product theme"),
        "unexpected error: {error}"
    );
}

#[test]
fn gpui_product_theme_pair_rejects_same_mode_substitution() {
    let mut host = ViewHost::new(al_view(), AttachEpochAllocator::new().mint());
    host.mount(source_spec()).expect("mount");
    host.drain_events();
    let mount = themed_view_mount(host, ThemeFixture::Dark);
    let dark = validate_view_mount_theme(&mount, ThemeFixture::Dark)
        .expect("valid product mount")
        .product()
        .clone();
    let error = validate_light_dark_pair(&dark, &dark)
        .expect_err("dark/dark must not pass as a light/dark pair");
    assert!(
        error.contains("expected light/dark evidence"),
        "unexpected error: {error}"
    );
}

struct WorkspaceThemedRun {
    theme: ProductThemeEvidence,
    selected: Vec<Option<usize>>,
    mounted: Vec<(&'static str, bool)>,
    actions: Vec<CommandAction>,
    cell_checks: Vec<(String, bool)>,
    drawn: DrawnProjection,
}

fn workspace_cell_checks(cells: &Value) -> Vec<(String, bool)> {
    cells
        .get("checks")
        .and_then(Value::as_array)
        .expect("workspace cell evidence checks")
        .iter()
        .map(|check| {
            (
                check
                    .get("name")
                    .and_then(Value::as_str)
                    .expect("check name")
                    .to_string(),
                check
                    .get("pass")
                    .and_then(Value::as_bool)
                    .expect("check pass"),
            )
        })
        .collect()
}

fn run_workspace_with_theme(fixture: ThemeFixture) -> WorkspaceThemedRun {
    let fixture_data = dataset_workspace();
    let mut gui = GpuiGuiTest::new();
    let (window, mount_evidence) =
        mount_gpui_with_theme(&mut gui, fixture_data.spec.clone(), fixture);
    let outcome = dataset_workspace_scenario(&mut gui, window).expect("dataset workspace scenario");
    let actions = command_actions(&outcome.intents);
    let redactions = [
        (
            fixture_data.dir.display().to_string(),
            "<fixture-dir>".to_string(),
        ),
        (
            fixture_data.job_id.as_str().to_string(),
            "<fixture-job-id>".to_string(),
        ),
        (
            fixture_data.capture_input_id.clone(),
            "<fixture-capture-input-id>".to_string(),
        ),
        (
            fixture_data.source_input_id.clone(),
            "<fixture-source-input-id>".to_string(),
        ),
    ];
    let drawn = capture_drawn_projection(&gui, window, &redactions, fixture);

    assert_eq!(
        actions,
        vec![
            (
                command::WORKSPACE_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 1 })),
            ),
            (
                command::WORKSPACE_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 2 })),
            ),
            (
                command::WORKSPACE_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 0 })),
            ),
        ],
        "workspace tab-select intents for {fixture:?}"
    );
    assert_eq!(outcome.selected, vec![Some(1), Some(2), Some(0)]);
    assert!(
        outcome.mounted.iter().all(|(_, mounted)| *mounted),
        "all workspace tab components mounted for {fixture:?}: {:?}",
        outcome.mounted
    );
    let (cells_ok, cells) = dataset_workspace_cells(&fixture_data);
    assert!(
        cells_ok,
        "dataset workspace cell oracle failed for {fixture:?}: {cells}"
    );

    WorkspaceThemedRun {
        theme: mount_evidence.product().clone(),
        selected: outcome.selected,
        mounted: outcome.mounted,
        actions,
        cell_checks: workspace_cell_checks(&cells),
        drawn,
    }
}

#[test]
fn gpui_dataset_workspace_matches_across_product_light_and_dark() {
    let light = run_workspace_with_theme(ThemeFixture::Light);
    let dark = run_workspace_with_theme(ThemeFixture::Dark);

    validate_light_dark_pair(&light.theme, &dark.theme).expect("light/dark theme oracle");
    assert_eq!(light.actions, dark.actions);
    assert_eq!(light.selected, dark.selected);
    assert_eq!(light.mounted, dark.mounted);
    assert_eq!(
        light.cell_checks, dark.cell_checks,
        "independent typed-cell oracle outcomes must agree"
    );
    assert_eq!(
        light.drawn, dark.drawn,
        "theme must not change the workspace drawn plan"
    );
}

#[test]
fn gpui_workspace_drawn_projection_detects_plan_mutation() {
    let light = run_workspace_with_theme(ThemeFixture::Light);
    let mut mutated = light.drawn.clone();
    let (_, plan) = mutated
        .iter_mut()
        .find(|(_, plan)| plan.contains("Waveform"))
        .expect("workspace drawn plan must include a waveform");
    *plan = plan.replacen("0..24", "0..25", 1);
    assert_ne!(
        light.drawn, mutated,
        "a shifted waveform bin must fail the cross-mode comparison"
    );
}

#[test]
fn gpui_desktop_jobs_scenario_passes_with_declared_capabilities() {
    let (_dir, spec, job_id) = desktop_spec();
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui(&mut gui, spec);

    let outcome = desktop_jobs_scenario(&mut gui, window).expect("desktop jobs scenario");

    assert_eq!(outcome.jobs_selected, Some(0));
    assert_eq!(
        command_actions(&outcome.intents),
        vec![
            (
                command::JOB_TARGET.to_string(),
                command::ACTION_SELECT.to_string(),
                Some(json!({ "row": 0 })),
            ),
            (
                command::DESKTOP_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 1 })),
            ),
            (
                command::JOB_TARGET.to_string(),
                command::ACTION_RESUME.to_string(),
                Some(json!({ "job_id": job_id.as_str() })),
            ),
        ],
        "select → tab-select → resume intents"
    );

    let mut report = al_scenario_report(
        &gui,
        "run-gpui-desktop-jobs",
        SCENARIO_DESKTOP_JOBS,
        CASE_JOB_SELECT_RESUME,
    );
    report.targets = vec![outcome.target];
    report.observed = Some(json!({
        "actions": command_actions(&outcome.intents),
        "jobs_selected": outcome.jobs_selected,
    }));
    report.verdict = ScenarioVerdict::Pass;

    assert_eq!(gui.driver(), ScenarioDriver::GpuiSimulated);
    assert_eq!(report.driver, ScenarioDriver::GpuiSimulated);
    assert_eq!(report.verdict, ScenarioVerdict::Pass);
    assert_eq!(report.verdict.lane_status(), "pass");
    // GPUI adapter が正直に申告する能力は semantic action/text entry +
    // multi-window + measured toolkit input。dispatch_input は hit-test を通らない
    // semantic 注入であり、real OS / pixel の証拠へ昇格しない。
    assert_eq!(
        report.capabilities,
        BTreeSet::from([
            ScenarioCapability::SemanticAction,
            ScenarioCapability::SemanticTextEntry,
            ScenarioCapability::MultiWindow,
            ScenarioCapability::SimulatedPointerOrKeyboard,
        ])
    );
    for absent in [
        ScenarioCapability::RealOsPointerOrKeyboard,
        ScenarioCapability::Ime,
        ScenarioCapability::VisualCapture,
        ScenarioCapability::NativePluginDock,
    ] {
        assert!(
            !report.capabilities.contains(&absent),
            "{absent:?} must not be claimed by the gpui-test adapter"
        );
    }
}

#[test]
fn gpui_seek_commit_reprojects_the_same_production_viewport_as_fake() {
    let mut fixture = ProductionTimeline::new(30);
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui(&mut gui, fixture.screen());

    let (target, observed) = production_timeline_scenario(&mut gui, &mut fixture, window)
        .unwrap_or_else(|error| panic!("production timeline scenario: {error}"));

    let mut report = al_scenario_report(
        &gui,
        "run-gpui-production-timeline",
        SCENARIO_SOURCE_SEEK,
        CASE_SEEK_COMMIT,
    );
    report.targets = vec![target];
    report.expected = Some(json!({
        "viewport_s_after_seek": [10.0, 20.0],
        "zoom_widths_s": [5.0, 2.5, 10.0, 20.0, 30.0, 30.0, 10.0],
        "final_zoom_reprojected": true,
    }));
    report.observed = Some(observed);
    report.verdict = ScenarioVerdict::Pass;
    assert_eq!(report.driver, ScenarioDriver::GpuiSimulated);
    assert_eq!(report.verdict.lane_status(), "pass");
}

#[test]
fn gpui_and_fake_run_the_same_scenarios_with_equal_evidence() {
    let (_dir, desktop, _job_id) = desktop_spec();
    let source = source_spec();

    // Fake adapter: 2 window に desktop / source を mount。
    let mut fake = FakeGuiTest::new();
    let f_desktop = fake.open_window();
    fake.mount_view(f_desktop, al_view(), desktop.clone())
        .expect("mount fake desktop");
    let f_source = fake.open_window();
    fake.mount_view(f_source, al_view(), source.clone())
        .expect("mount fake source");
    let f_jobs = desktop_jobs_scenario(&mut fake, f_desktop).expect("fake desktop scenario");
    let f_seek = source_seek_scenario(&mut fake, f_source, 0.05).expect("fake seek scenario");

    // GPUI adapter: 同じ spec を 2 window に mount(MultiWindow)。
    let mut gpui = GpuiGuiTest::new();
    let g_desktop = mount_gpui(&mut gpui, desktop);
    let g_source = mount_gpui(&mut gpui, source);
    let g_jobs = desktop_jobs_scenario(&mut gpui, g_desktop).expect("gpui desktop scenario");
    let g_seek = source_seek_scenario(&mut gpui, g_source, 0.05).expect("gpui seek scenario");

    // 同一 scenario が両 driver で同じ CommandIntent を発行する。
    let f_actions: Vec<_> = f_jobs.intents.iter().map(|m| &m.intent).collect();
    let g_actions: Vec<_> = g_jobs.intents.iter().map(|m| &m.intent).collect();
    assert_eq!(f_actions, g_actions, "desktop jobs intents must match");
    assert_eq!(
        command_actions(&f_jobs.intents),
        command_actions(&g_jobs.intents)
    );
    assert_eq!(f_jobs.jobs_selected, g_jobs.jobs_selected);

    let f_commits: Vec<&CommandIntent> = f_seek
        .intents
        .iter()
        .filter(|m| matches!(m.intent, CommandIntent::Commit { .. }))
        .map(|m| &m.intent)
        .collect();
    let g_commits: Vec<&CommandIntent> = g_seek
        .intents
        .iter()
        .filter(|m| matches!(m.intent, CommandIntent::Commit { .. }))
        .map(|m| &m.intent)
        .collect();
    assert_eq!(f_commits, g_commits, "seek commit intents must match");
    let f_plain = f_seek.snapshot.committed.expect("fake committed").plain;
    let g_plain = g_seek.snapshot.committed.expect("gpui committed").plain;
    assert!(
        (f_plain - g_plain).abs() < 1e-12,
        "committed plain values diverge: {f_plain} vs {g_plain}"
    );
}

#[test]
fn gpui_target_resolution_and_stale_pins_cover_al_view() {
    let (_dir, spec, _job_id) = desktop_spec();
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui(&mut gui, spec);
    let jobs = ComponentKey::from(JOBS_KEY);

    // WindowId + ViewInstanceId + ComponentKey の解決。
    let target: ScenarioTarget = gui
        .resolve_target(&TargetQuery::new(window, al_view()).component(jobs.clone()))
        .expect("resolve jobs target");
    assert_eq!(target.window, window);
    assert_eq!(target.view, al_view());
    assert_eq!(target.component, Some(jobs.clone()));

    // 未知 component / view / window は明示 error。
    let err = gui
        .resolve_target(
            &TargetQuery::new(window, al_view()).component(ComponentKey::from("no-such-key")),
        )
        .expect_err("unknown component must fail");
    assert!(matches!(err, ScenarioError::UnknownComponent { .. }));

    let err = gui
        .resolve_target(&TargetQuery::new(
            window,
            ViewInstanceId::new(999).expect("nonzero"),
        ))
        .expect_err("unknown view must fail");
    assert!(matches!(err, ScenarioError::NoSuchView { .. }));

    let err = gui
        .resolve_target(&TargetQuery::new(
            WindowId::new(999).expect("nonzero"),
            al_view(),
        ))
        .expect_err("unknown window must fail");
    assert!(matches!(err, ScenarioError::NoSuchWindow { .. }));

    // detach で generation が進み、pin 済み target は stale。
    gui.detach_view(window, "test-detach").expect("detach");
    let err = gui
        .observe(&target, &jobs)
        .expect_err("detached view must stale the target");
    assert!(
        matches!(err, ScenarioError::StaleGeneration { .. }),
        "expected StaleGeneration, got {err:?}"
    );
}

#[test]
fn gpui_unrunnable_items_report_unsupported_not_pass() {
    let (_dir, spec, _job_id) = desktop_spec();
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui(&mut gui, spec);
    let target = gui
        .resolve_target(
            &TargetQuery::new(window, al_view()).component(ComponentKey::from(JOBS_KEY)),
        )
        .expect("resolve");

    // pre-flight: GpuiSimulated が申告しない能力は Unsupported error。
    for capability in [
        ScenarioCapability::RealOsPointerOrKeyboard,
        ScenarioCapability::Ime,
        ScenarioCapability::VisualCapture,
        ScenarioCapability::NativePluginDock,
    ] {
        let err = gui
            .require_capabilities(&BTreeSet::from([capability]))
            .expect_err("capability must be unsupported");
        assert!(
            matches!(err, ScenarioError::Unsupported { .. }),
            "{capability:?}: {err:?}"
        );
    }

    // pixel capture は gpui-test platform に readback が無く
    // Unsupported を返す(draw plan を pixel 証拠にしない)。
    let outcome = gui
        .capture_frame(&target)
        .expect("capture_frame returns an honest outcome");
    assert!(
        matches!(
            outcome,
            ruviform_ui_test::CaptureOutcome::Unsupported { .. }
        ),
        "gpui-test capture must be Unsupported: {outcome:?}"
    );

    // golden step も Unsupported verdict を返す。
    let dir = al_testkit::temp::TempDir::new("al-scenario-golden-gpui");
    let store = BaselineStore::new(dir.to_path_buf());
    let key = GoldenKey {
        story_id: "al.desktop.jobs".to_string(),
        theme: "test".to_string(),
        state: "idle".to_string(),
        driver_class: "gpui-test".to_string(),
        os_class: std::env::consts::OS.to_string(),
        gpu_class: None,
        scale_factor: 1.0,
        font_class: None,
        revision: "test".to_string(),
    };
    let comparison = gui
        .golden_check(&target, &key, None, &store)
        .expect("golden_check returns a report");
    assert_eq!(comparison.report.verdict, GoldenVerdict::Unsupported);

    // ScenarioReport: driver=GpuiSimulated・verdict=Unsupported の
    // まま記録し、semantic pass を実機・pixel pass へ昇格しない。
    let mut report = al_scenario_report(
        &gui,
        "run-gpui-unsupported",
        SCENARIO_DESKTOP_JOBS,
        CASE_JOB_SELECT_RESUME,
    );
    report.required = BTreeSet::from([
        ScenarioCapability::RealOsPointerOrKeyboard,
        ScenarioCapability::VisualCapture,
    ]);
    report.verdict = ScenarioVerdict::Unsupported;
    report.detail = Some(
        "real OS input and pixel capture are not provided by the gpui-test adapter".to_string(),
    );
    assert_eq!(report.driver, ScenarioDriver::GpuiSimulated);
    assert_eq!(report.verdict, ScenarioVerdict::Unsupported);
    assert_eq!(report.verdict.lane_status(), "unsupported");
}

#[test]
fn gpui_dataset_workspace_scenario_switches_tabs_with_al_oracle() {
    let fixture = dataset_workspace();
    let mut gui = GpuiGuiTest::new();
    let window = mount_gpui(&mut gui, fixture.spec.clone());

    let outcome = dataset_workspace_scenario(&mut gui, window).expect("dataset workspace scenario");

    // Fake adapter と同一契約: al.workspace / tab-select / index 1,2,0。
    assert_eq!(
        command_actions(&outcome.intents),
        vec![
            (
                command::WORKSPACE_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 1 })),
            ),
            (
                command::WORKSPACE_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 2 })),
            ),
            (
                command::WORKSPACE_TARGET.to_string(),
                command::ACTION_TAB_SELECT.to_string(),
                Some(json!({ "index": 0 })),
            ),
        ],
        "workspace tab-select intents"
    );
    assert_eq!(outcome.selected, vec![Some(1), Some(2), Some(0)]);
    assert!(
        outcome.mounted.iter().all(|(_, mounted)| *mounted),
        "all workspace tab components mounted: {:?}",
        outcome.mounted
    );

    // AL 独立 oracle は adapter 非依存 — spec の typed cell を
    // fixture の既知期待値で照合する。
    let (cells_ok, cells) = dataset_workspace_cells(&fixture);
    assert!(cells_ok, "dataset workspace cell oracle failed: {cells}");

    let mut report = al_scenario_report(
        &gui,
        "run-gpui-dataset-workspace",
        SCENARIO_DATASET_WORKSPACE,
        CASE_WORKSPACE_TABS,
    );
    report.targets = vec![outcome.target];
    report.expected = Some(json!({
        "selected": [1, 2, 0],
        "cells": cells,
    }));
    report.observed = Some(json!({
        "actions": command_actions(&outcome.intents),
        "selected": outcome.selected,
        "mounted": outcome
            .mounted
            .iter()
            .map(|(key, mounted)| json!({ "key": key, "mounted": mounted }))
            .collect::<Vec<_>>(),
    }));
    report.evidence = vec!["crates/al-gui/tests/scenario_gpui.rs".to_string()];
    report.verdict = ScenarioVerdict::Pass;

    // semantic pass は GpuiSimulated のまま — 実機・pixel 証拠へ昇格しない。
    assert_eq!(report.driver, ScenarioDriver::GpuiSimulated);
    assert_eq!(report.verdict, ScenarioVerdict::Pass);
}
