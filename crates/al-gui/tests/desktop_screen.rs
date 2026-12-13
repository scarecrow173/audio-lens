//! AL-G4: al-desktop の root 画面(Jobs・Run・Dataset・新規ジョブの Tabs)の射影を
//! 実 job で検証する。`JobService::run` で作った job を base_dir に置き、Fake 層
//! (`ViewHost`)へ mount して tab の構造・Job 一覧・Run 結果・Dataset 画面・Job 作成 form を確かめる。

mod common;

use al_core::{JobId, StageKind};
use al_gui::command;
use al_gui::view::desktop::{
    CANCEL_KEY, DATASET_TAB_KEY, DESKTOP_KEY, JOB_CREATE_TAB_KEY, JOBS_TAB_KEY, RESUME_KEY,
    RUN_TAB_KEY, TAB_COUNT, desktop_screen, desktop_screen_with_form,
};
use al_gui::view::job_create::{JOB_CREATE_PANEL_KEY, JobCreateProjection};
use al_gui::view::run_screen::{JOBS_KEY, RUN_STATUS_KEY, STAGES_KEY};
use al_gui::view::screen::SPECTROGRAM_KEY;
use al_gui::view::workspace::{WORKSPACE_KEY, WORKSPACE_TAB_COUNT};
use al_service::jobs::{JobService, RunControl, RunSpec};
use al_service::parse_input_spec;
use al_testkit::temp::TempDir;
use common::{JOB_STAGES, make_job};
use ruviform_ui::dock::ViewInstanceId;
use ruviform_ui::view::{
    A11ySpec, AttachEpochAllocator, CellValue, ComponentKey, ComponentSpec, ComponentVisualState,
    InputSpec, InputValueSpec, PanelSpec, TabsSpec, ViewEvent, ViewHost, ViewSpec,
};
use serde_json::json;

fn mount(view: &ViewSpec) -> ViewHost {
    let mut host = ViewHost::new(
        ViewInstanceId::new(1).expect("nonzero"),
        AttachEpochAllocator::new().mint(),
    );
    host.mount(view.clone()).expect("mount");
    host
}

fn root_tabs(view: &ViewSpec) -> &TabsSpec {
    let ComponentSpec::Tabs(tabs) = &view.root else {
        panic!("root must be tabs");
    };
    tabs
}

/// `tabs` の key の child 画面。
fn tab<'a>(tabs: &'a TabsSpec, key: &str) -> &'a ComponentSpec {
    tabs.tabs
        .iter()
        .find(|t| t.key == ComponentKey::from(key))
        .map(|t| t.child.as_ref())
        .unwrap_or_else(|| panic!("tab {key} missing"))
}

/// 画面(Panel)の child を key で引く。
fn child<'a>(node: &'a ComponentSpec, key: &str) -> &'a ComponentSpec {
    let ComponentSpec::Panel(panel) = node else {
        panic!("{} must be a panel", node.kind());
    };
    panel
        .children
        .iter()
        .find(|c| c.key() == &ComponentKey::from(key))
        .unwrap_or_else(|| panic!("child {key} missing"))
}

fn label_text(node: &ComponentSpec) -> &str {
    let ComponentSpec::Label(label) = node else {
        panic!("{} must be a label", node.kind());
    };
    &label.text
}

fn setup() -> (TempDir, std::path::PathBuf, JobId) {
    let dir = TempDir::new("al-gui-desktop-screen");
    let base = dir.join("jobs");
    let job_id = make_job(&base, &dir.join("cap.wav"));
    (dir, base, job_id)
}

#[test]
fn desktop_mounts_jobs_run_dataset_and_job_create_tabs_for_the_selected_job() {
    let (_dir, base, job_id) = setup();
    let view = desktop_screen(Some(&base), Some(&job_id));

    let tabs = root_tabs(&view);
    assert_eq!(tabs.key, ComponentKey::from(DESKTOP_KEY));
    let keys: Vec<&str> = tabs.tabs.iter().map(|t| t.key.0.as_str()).collect();
    assert_eq!(
        keys,
        [
            JOBS_TAB_KEY,
            RUN_TAB_KEY,
            DATASET_TAB_KEY,
            JOB_CREATE_TAB_KEY
        ]
    );

    let host = mount(&view);
    for key in keys {
        assert!(
            host.observe(&ComponentKey::from(key))
                .expect("tab mounted")
                .mounted
        );
    }

    let ComponentSpec::Table(jobs) = child(tab(tabs, JOBS_TAB_KEY), JOBS_KEY) else {
        panic!("jobs must be a table");
    };
    assert_eq!(jobs.rows.len(), 1);
    assert_eq!(
        jobs.rows[0][0],
        Some(CellValue::Text(job_id.as_str().to_string()))
    );

    let run = tab(tabs, RUN_TAB_KEY);
    assert_eq!(
        label_text(child(run, RUN_STATUS_KEY)),
        format!(
            "job {}: completed {JOB_STAGES}/{JOB_STAGES}, failed 0",
            job_id.as_str()
        )
    );
    let ComponentSpec::Table(stages) = child(run, STAGES_KEY) else {
        panic!("stages must be a table");
    };
    assert_eq!(stages.rows.len(), JOB_STAGES);
    assert!(
        stages
            .rows
            .iter()
            .all(|r| r[1] == Some(CellValue::Text("completed".to_string())))
    );

    let ComponentSpec::Tabs(dataset) = tab(tabs, DATASET_TAB_KEY) else {
        panic!("dataset must be the workspace tabs");
    };
    assert_eq!(dataset.key, ComponentKey::from(WORKSPACE_KEY));
    let spectrogram = tab(dataset, "tab-spectrogram");
    assert!(
        matches!(child(spectrogram, SPECTROGRAM_KEY), ComponentSpec::Spectrogram(s) if !s.columns.is_empty())
    );
}

#[test]
fn jobs_tab_lists_jobs_while_run_and_dataset_report_no_selection() {
    let (_dir, base, job_id) = setup();
    let view = desktop_screen(Some(&base), None);
    let tabs = root_tabs(&view);

    let ComponentSpec::Table(jobs) = child(tab(tabs, JOBS_TAB_KEY), JOBS_KEY) else {
        panic!("jobs must be a table");
    };
    assert_eq!(
        jobs.rows[0][0],
        Some(CellValue::Text(job_id.as_str().to_string()))
    );
    assert_eq!(
        label_text(child(tab(tabs, RUN_TAB_KEY), "run-view-unavailable")),
        "unavailable: not found: no job selected"
    );
    assert_eq!(
        label_text(child(
            tab(tabs, DATASET_TAB_KEY),
            "dataset-view-unavailable"
        )),
        "unavailable: not found: no job selected"
    );
    mount(&view);
}

#[test]
fn without_base_dir_every_tab_reports_the_missing_base() {
    let view = desktop_screen(None, None);
    let tabs = root_tabs(&view);
    for (key, panel_key) in [
        (JOBS_TAB_KEY, "jobs-view"),
        (RUN_TAB_KEY, "run-view"),
        (DATASET_TAB_KEY, "dataset-view"),
    ] {
        assert_eq!(
            label_text(child(tab(tabs, key), &format!("{panel_key}-unavailable"))),
            "unavailable: not found: base_dir is not set"
        );
    }
    mount(&view);
}

#[test]
fn job_create_tab_mounts_inputs_validation_label_and_run_controls_without_base_dir() {
    let view = desktop_screen(None, None);
    let tabs = root_tabs(&view);
    let form = tab(tabs, JOB_CREATE_TAB_KEY);
    let ComponentSpec::Panel(panel) = form else {
        panic!("job create must be a panel");
    };
    assert_eq!(panel.key, ComponentKey::from(JOB_CREATE_PANEL_KEY));
    assert_eq!(
        label_text(child(form, command::JOB_CREATE_VALIDATION_KEY)),
        ""
    );

    for key in [
        command::job_create_input_key(0, "path"),
        command::job_create_input_key(0, "role"),
        command::job_create_input_key(0, "input_id"),
        command::JOB_CREATE_STAGES_KEY.to_string(),
        command::JOB_CREATE_CONFIG_KEY.to_string(),
    ] {
        assert!(
            matches!(child(form, &key), ComponentSpec::Input(input) if input.target == command::JOB_CREATE_TARGET && input.action == command::ACTION_JOB_CREATE_SET_FIELD),
            "{key}"
        );
    }
    let ComponentSpec::Button(add) = child(form, command::JOB_CREATE_ADD_INPUT_KEY) else {
        panic!("add input must be a button");
    };
    assert_eq!(add.target, command::JOB_CREATE_TARGET);
    assert_eq!(add.action, command::ACTION_JOB_CREATE_ADD_INPUT);
    let ComponentSpec::Button(run) = child(form, command::JOB_CREATE_RUN_KEY) else {
        panic!("run must be a button");
    };
    assert_eq!(run.target, command::JOB_CREATE_TARGET);
    assert_eq!(run.action, command::ACTION_JOB_CREATE_RUN);

    let host = mount(&view);
    for key in [
        command::job_create_input_key(0, "path"),
        command::JOB_CREATE_STAGES_KEY.to_string(),
        command::JOB_CREATE_RUN_KEY.to_string(),
        command::JOB_CREATE_VALIDATION_KEY.to_string(),
    ] {
        assert!(
            host.observe(&ComponentKey::from(key.as_str()))
                .expect("form component")
                .mounted,
            "{key}"
        );
    }
}

#[test]
fn job_create_projection_controls_row_count_and_validation_text() {
    let form = JobCreateProjection {
        input_count: 2,
        validation: "unknown input role".to_string(),
    };
    let view = desktop_screen_with_form(None, None, &al_gui::TimelineNavigation::default(), &form);
    let tabs = root_tabs(&view);
    let form_tab = tab(tabs, JOB_CREATE_TAB_KEY);
    assert_eq!(
        label_text(child(form_tab, command::JOB_CREATE_VALIDATION_KEY)),
        "unknown input role"
    );
    assert!(matches!(
        child(form_tab, &command::job_create_input_key(1, "path")),
        ComponentSpec::Input(_)
    ));
    let ComponentSpec::Panel(panel) = form_tab else {
        panic!("job create must be a panel");
    };
    assert!(
        !panel
            .children
            .iter()
            .any(|c| c.key()
                == &ComponentKey::from(command::job_create_input_key(2, "path").as_str())),
        "projection input_count=2 must not mount a third row"
    );
}

#[test]
fn job_create_input_submission_emits_the_service_field_command() {
    let view = desktop_screen(None, None);
    let mut host = mount(&view);
    host.drain_events();
    let key_string = command::job_create_input_key(0, "role");
    let key = ComponentKey::from(key_string.as_str());
    host.submit_input(host.generation(), &key, "capture_bug")
        .expect("submit role");

    let intents: Vec<serde_json::Value> = host
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            ViewEvent::Intent { intent, .. } => Some(serde_json::to_value(intent).expect("json")),
            _ => None,
        })
        .collect();
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0]["target"], command::JOB_CREATE_TARGET);
    assert_eq!(intents[0]["control_id"], key_string);
    assert_eq!(intents[0]["action"], command::ACTION_JOB_CREATE_SET_FIELD);
    assert_eq!(intents[0]["params"], json!({ "value": "capture_bug" }));
}

#[test]
fn viewhost_submit_input_parse_rejection_emits_no_command() {
    let numeric_probe = ViewSpec {
        root: ComponentSpec::Panel(PanelSpec {
            key: ComponentKey::from("numeric-probe-panel"),
            title: None,
            children: vec![ComponentSpec::Input(InputSpec {
                key: ComponentKey::from("numeric-probe"),
                label: "numeric probe".to_string(),
                target: "test.numeric".to_string(),
                action: "set".to_string(),
                param: "value".to_string(),
                value: InputValueSpec::Number {
                    min: Some(0.0),
                    max: Some(1.0),
                },
                visual: ComponentVisualState::default(),
                a11y: A11ySpec::default(),
            })],
            visual: ComponentVisualState::default(),
            a11y: A11ySpec::default(),
        }),
    };
    let mut host = mount(&numeric_probe);
    host.drain_events();
    let key = ComponentKey::from("numeric-probe");
    let err = host
        .submit_input(host.generation(), &key, "not-a-number")
        .expect_err("unparseable number must be rejected");
    assert!(
        matches!(err, ruviform_ui::view::ViewError::InvalidInput { .. }),
        "{err:?}"
    );
    assert!(
        host.drain_events()
            .into_iter()
            .all(|e| !matches!(e, ViewEvent::Intent { .. })),
        "a rejected submit must not emit a command intent"
    );
}

fn copy_dir(src: &std::path::Path, dst: &std::path::Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let target = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn dataset_tab_opens_the_requested_job_not_the_id_in_its_manifest() {
    let (_dir, base, job_id) = setup();
    // job の複製: manifest は元の job id のまま、analysis は持たない。
    let copy = JobId::new();
    copy_dir(&base.join(job_id.as_str()), &base.join(copy.as_str()));
    std::fs::remove_dir_all(base.join(copy.as_str()).join("analysis")).unwrap();

    let view = desktop_screen(Some(&base), Some(&copy));
    let tabs = root_tabs(&view);
    assert!(
        label_text(child(
            tab(tabs, DATASET_TAB_KEY),
            "dataset-view-unavailable"
        ))
        .starts_with("unavailable: "),
        "the requested job has no dataset, so the tab must not show the manifest job's dataset"
    );
}

#[test]
fn job_without_dataset_stage_fails_only_the_dataset_tab() {
    let dir = TempDir::new("al-gui-desktop-no-dataset");
    let base = dir.join("jobs");
    let wav = dir.join("cap.wav");
    let samples: Vec<i16> = (0..4_800).map(|i| (i % 400) as i16 - 200).collect();
    std::fs::write(&wav, al_testkit::media::wav_s16_bytes(1, 48_000, &samples)).unwrap();
    let spec = RunSpec {
        inputs: vec![parse_input_spec(&format!("capture_bug:{}", wav.display())).unwrap()],
        stages: Some(vec![StageKind::Ingest]),
        config: json!({}),
    };
    let (job_id, _) = JobService::new(&base)
        .run(spec, &RunControl::default())
        .unwrap();

    let view = desktop_screen(Some(&base), Some(&job_id));
    let tabs = root_tabs(&view);
    assert!(
        matches!(child(tab(tabs, JOBS_TAB_KEY), JOBS_KEY), ComponentSpec::Table(t) if t.rows.len() == 1)
    );
    assert!(
        matches!(child(tab(tabs, RUN_TAB_KEY), STAGES_KEY), ComponentSpec::Table(t) if t.rows.len() == 1)
    );
    assert!(
        label_text(child(
            tab(tabs, DATASET_TAB_KEY),
            "dataset-view-unavailable"
        ))
        .starts_with("unavailable: ")
    );
    mount(&view);
}

#[test]
fn a_job_outside_the_base_dir_fails_only_its_tabs() {
    let (_dir, base, _job_id) = setup();
    let missing = JobId::new();
    let view = desktop_screen(Some(&base), Some(&missing));
    let tabs = root_tabs(&view);

    assert!(
        matches!(child(tab(tabs, JOBS_TAB_KEY), JOBS_KEY), ComponentSpec::Table(t) if t.rows.len() == 1)
    );
    assert_eq!(
        label_text(child(tab(tabs, RUN_TAB_KEY), "run-view-unavailable")),
        format!("unavailable: job {} not found", missing.as_str())
    );
    assert_eq!(
        label_text(child(
            tab(tabs, DATASET_TAB_KEY),
            "dataset-view-unavailable"
        )),
        format!("unavailable: job {} not found", missing.as_str())
    );
    mount(&view);
}

#[test]
fn desktop_tabs_are_selectable_by_pointer_on_the_desktop_target() {
    let (_dir, base, job_id) = setup();
    let view = desktop_screen(Some(&base), Some(&job_id));
    let tabs = root_tabs(&view);
    assert_eq!(tabs.tabs.len(), TAB_COUNT);
    assert_eq!(
        tabs.selection.as_ref().map(|s| s.target.as_str()),
        Some(command::DESKTOP_TARGET)
    );

    let mut host = mount(&view);
    let key = ComponentKey::from(DESKTOP_KEY);
    host.select_tab(host.generation(), &key, 1)
        .expect("select the run tab");
    let intents: Vec<serde_json::Value> = host
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            ViewEvent::Intent { intent, .. } => Some(serde_json::to_value(intent).expect("json")),
            _ => None,
        })
        .collect();
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0]["target"], command::DESKTOP_TARGET);
    assert_eq!(intents[0]["action"], command::ACTION_TAB_SELECT);
    assert_eq!(intents[0]["params"], json!({ "index": 1 }));
    assert_eq!(host.observe(&key).expect("tabs").selected, Some(1));
}

#[test]
fn workspace_tabs_are_selectable_by_pointer_on_the_workspace_target() {
    let (_dir, base, job_id) = setup();
    let view = desktop_screen(Some(&base), Some(&job_id));
    let tabs = root_tabs(&view);
    let ComponentSpec::Tabs(workspace) = tab(tabs, DATASET_TAB_KEY) else {
        panic!("dataset must be the workspace tabs");
    };
    assert_eq!(workspace.key, ComponentKey::from(WORKSPACE_KEY));
    let keys: Vec<&str> = workspace.tabs.iter().map(|t| t.key.0.as_str()).collect();
    assert_eq!(keys, ["tab-source", "tab-spectrogram", "tab-analysis"]);
    assert_eq!(workspace.tabs.len(), WORKSPACE_TAB_COUNT);
    assert_eq!(
        workspace.selection.as_ref().map(|s| s.target.as_str()),
        Some(command::WORKSPACE_TARGET)
    );

    let mut host = mount(&view);
    let key = ComponentKey::from(WORKSPACE_KEY);
    host.select_tab(host.generation(), &key, 1)
        .expect("select the spectrogram tab");
    let intents: Vec<serde_json::Value> = host
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            ViewEvent::Intent { intent, .. } => Some(serde_json::to_value(intent).expect("json")),
            _ => None,
        })
        .collect();
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0]["target"], command::WORKSPACE_TARGET);
    assert_eq!(intents[0]["action"], command::ACTION_TAB_SELECT);
    assert_eq!(intents[0]["params"], json!({ "index": 1 }));
    assert_eq!(host.observe(&key).expect("tabs").selected, Some(1));
}

#[test]
fn jobs_table_selects_jobs_and_run_tab_offers_resume_and_cancel() {
    let (_dir, base, job_id) = setup();
    let view = desktop_screen(Some(&base), Some(&job_id));
    let tabs = root_tabs(&view);

    let ComponentSpec::Table(jobs) = child(tab(tabs, JOBS_TAB_KEY), JOBS_KEY) else {
        panic!("jobs must be a table");
    };
    assert_eq!(
        jobs.selection.as_ref().map(|s| s.target.as_str()),
        Some(command::JOB_TARGET)
    );

    let run = tab(tabs, RUN_TAB_KEY);
    let ComponentSpec::Button(resume) = child(run, RESUME_KEY) else {
        panic!("resume must be a button");
    };
    assert_eq!(resume.target, command::JOB_TARGET);
    assert_eq!(resume.action, command::ACTION_RESUME);
    assert_eq!(resume.params, Some(json!({ "job_id": job_id.as_str() })));

    let ComponentSpec::Button(cancel) = child(run, CANCEL_KEY) else {
        panic!("cancel must be a button");
    };
    assert_eq!(cancel.target, command::JOB_TARGET);
    assert_eq!(cancel.action, command::ACTION_CANCEL);
    assert_eq!(cancel.params, None);
    mount(&view);
}
