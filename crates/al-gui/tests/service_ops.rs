//! `al-gui` の Service op 層を headless 検証する(`UiRuntime` 経由、
//! webview feature 不要)。フロントエンドが発行する intent と同じ
//! `dispatch_op` 経路で、op の契約・エラー分類・`rvf://data` 登録を
//! 確認する。

mod common;

use std::path::PathBuf;
use std::time::Duration;

use al_core::{InputId, JobId};
use al_gui::AlGuiService;
use al_gui::command;
use al_gui::view::desktop::TAB_COUNT;
use al_gui::view::workspace::WORKSPACE_TAB_COUNT;
use ruviform_ui::data::{DataRegistry, DataRequest};
use ruviform_ui::ipc::{Event, JobState, codes};
use ruviform_ui::runtime::UiRuntime;
use ruviform_ui::{CallOutcome, Service, ServiceContext};
use serde_json::{Value, json};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = al_testkit::temp::test_tmp_root().join(format!("al-gui-ops-{tag}-{}", JobId::new()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn wav_path(dir: &std::path::Path) -> PathBuf {
    let samples: Vec<i16> = (0..48_000).map(|i| (i % 400) as i16 - 200).collect();
    let path = dir.join("cap.wav");
    std::fs::write(&path, al_testkit::media::wav_s16_bytes(1, 48_000, &samples)).unwrap();
    path
}

fn runtime() -> UiRuntime {
    let mut rt = UiRuntime::new(DataRegistry::new());
    rt.register_service(AlGuiService::new()).unwrap();
    rt
}

/// dispatch → `ok` の data を取り出す。
fn call_ok(rt: &mut UiRuntime, id: &str, op: &str, params: Value) -> Value {
    let events = rt.dispatch_op(id, op, params);
    match events.as_slice() {
        [
            Event::Result {
                ok: true,
                data: Some(data),
                ..
            },
        ] => data.clone(),
        other => panic!("{op} expected result_ok, got {other:?}"),
    }
}

fn call_err(rt: &mut UiRuntime, id: &str, op: &str, params: Value) -> ruviform_ui::ipc::ErrorBody {
    let events = rt.dispatch_op(id, op, params);
    match events.as_slice() {
        [
            Event::Result {
                ok: false,
                error: Some(err),
                ..
            },
        ] => err.clone(),
        other => panic!("{op} expected result_err, got {other:?}"),
    }
}

/// job event が来るまで poll し、終了 state を返す。
fn wait_job(
    rt: &mut UiRuntime,
) -> (
    u64,
    JobState,
    Option<Value>,
    Option<ruviform_ui::ipc::ErrorBody>,
) {
    for _ in 0..600 {
        for ev in rt.poll(Some(Duration::from_millis(50))) {
            if let Event::Job {
                job,
                state,
                data,
                error,
                ..
            } = ev
                && matches!(
                    state,
                    JobState::Finished | JobState::Failed | JobState::Cancelled
                )
            {
                return (job, state, data, error);
            }
        }
    }
    panic!("job did not finish");
}

#[test]
fn capabilities_expose_al_ops() {
    let mut rt = runtime();
    let caps = call_ok(&mut rt, "c1", "sys.capabilities", json!({}));
    let ops: Vec<&str> = caps["ops"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|o| o["name"].as_str())
        .collect();
    for expected in [
        "al.app.info",
        "al.job.run",
        "al.job.resume",
        "al.job.inspect",
        "al.job.list",
        "al.ds.open",
        "al.ds.features",
        "al.view.waveform",
        "al.view.spectrogram",
    ] {
        assert!(ops.contains(&expected), "missing op {expected}: {ops:?}");
    }
}

#[test]
fn invalid_params_are_mapped_to_invalid_params_code() {
    let mut rt = runtime();
    // base_dir 未設定 + 必須パラメータ欠落は protocol 的な invalid。
    let err = call_err(&mut rt, "e1", "al.job.list", json!({}));
    assert_eq!(err.code, codes::INVALID_PARAMS);
    let err = call_err(&mut rt, "e2", "al.ds.open", json!({"job_id": "JOB-nope"}));
    assert!(err.code == codes::INVALID_PARAMS || err.code == "not_found");
}

#[test]
fn ds_open_missing_dataset_fails_with_error_result() {
    let mut rt = runtime();
    let err = call_err(
        &mut rt,
        "e1",
        "al.ds.open",
        json!({"root": "C:/definitely/not/here"}),
    );
    assert!(!err.message.is_empty());
}

#[test]
fn job_run_inspect_and_dataset_browse_headless() {
    let dir = temp_dir("e2e");
    let jobs = dir.join("jobs");
    let wav = wav_path(&dir);
    let mut rt = runtime();

    call_ok(
        &mut rt,
        "cfg",
        "al.app.configure",
        json!({"base_dir": jobs.to_string_lossy()}),
    );

    // run: ingest → cheap_analysis → dataset (JobSpec で非同期)。
    let spawn = call_ok(
        &mut rt,
        "run1",
        "al.job.run",
        json!({
            "inputs": [{"role": "capture_bug", "path": wav.to_string_lossy()}],
            "stages": ["ingest", "cheap_analysis", "dataset"],
        }),
    );
    assert!(spawn.get("job").and_then(Value::as_u64).is_some());
    let (_, state, data, error) = wait_job(&mut rt);
    assert_eq!(state, JobState::Finished, "job failed: {error:?}");
    let job_id = data.unwrap()["job_id"].as_str().unwrap().to_string();

    // inspect: manifest + dataset_ready。
    let insp = call_ok(&mut rt, "i1", "al.job.inspect", json!({"job_id": job_id}));
    assert_eq!(insp["dataset_ready"], true);

    // dataset session を開く。
    let opened = call_ok(&mut rt, "d1", "al.ds.open", json!({"job_id": job_id}));
    let session = opened["session"].as_u64().unwrap();

    // overview/features から validity 保持データが取れる。
    let ov = call_ok(&mut rt, "d2", "al.ds.overview", json!({"session": session}));
    assert!(ov["timeline"]["inputs"].as_array().unwrap().len() == 1);
    let feats = call_ok(&mut rt, "d3", "al.ds.features", json!({"session": session}));
    let records = feats["records"].as_array().unwrap();
    assert!(!records.is_empty());
    assert!(records.iter().all(|r| r.get("validity").is_some()));

    // 波形 view → rvf://data 登録済み source が返り、有界 read で読める。
    let input_id = ov["timeline"]["inputs"][0]["input_id"].as_str().unwrap();
    let view = call_ok(
        &mut rt,
        "v1",
        "al.view.waveform",
        json!({
            "session": session,
            "input_id": input_id,
            "channel": 0,
            "start_s": 0.0,
            "end_s": 0.02,
            "bins": 64,
        }),
    );
    let name = view["source"].as_str().unwrap();
    assert_eq!(view["meta"]["format"], "RVBW");
    let chunk = rt
        .data()
        .read(&DataRequest {
            name: name.to_string(),
            offset: 0,
            len: Some(4),
        })
        .unwrap();
    assert_eq!(&chunk.bytes[..], b"RVBW");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn job_cancel_op_is_routed() {
    let mut rt = runtime();
    // 実行中でない job id への cancel は UNKNOWN_JOB。
    let err = call_err(&mut rt, "x1", "job.cancel", json!({"job": 99}));
    assert_eq!(err.code, codes::UNKNOWN_JOB);
}

fn command_params(target: &str, action: &str, params: Value) -> Value {
    command_params_with_control(target, "job-table", action, params)
}

fn command_params_with_control(
    target: &str,
    control_id: &str,
    action: &str,
    params: Value,
) -> Value {
    json!({
        "command_id": "c",
        "expect_receipt": true,
        "intent": {
            "kind": "action",
            "target": target,
            "control_id": control_id,
            "sequence": 1,
            "action": action,
            "params": params,
        },
    })
}

fn form_input_command(row: usize, field: &str, value: &str) -> Value {
    command_params_with_control(
        command::JOB_CREATE_TARGET,
        &command::job_create_input_key(row, field),
        command::ACTION_JOB_CREATE_SET_FIELD,
        json!({"value": value}),
    )
}

fn form_command(control_id: &str, action: &str, params: Value) -> Value {
    command_params_with_control(command::JOB_CREATE_TARGET, control_id, action, params)
}

fn gesture_params(kind: &str, target: &str, plain: f64) -> Value {
    let mut intent = json!({
        "kind": kind,
        "target": target,
        "control_id": "seek",
        "sequence": 1,
        "gesture_id": "g1",
    });
    if kind == "cancel" {
        intent["reason"] = json!("explicit");
    } else {
        intent["value"] = json!({ "plain": plain, "normalized": 0.5 });
    }
    json!({
        "command_id": "c",
        "expect_receipt": true,
        "intent": intent,
    })
}

fn service_runtime(base: &std::path::Path) -> UiRuntime {
    let mut rt = UiRuntime::new(DataRegistry::new());
    rt.register_service(AlGuiService::with_base_dir(base))
        .unwrap();
    rt
}

#[test]
fn command_select_maps_row_to_job_and_replies_applied() {
    let dir = temp_dir("command-select");
    let base = dir.join("jobs");
    let job_id = common::make_job(&base, &dir.join("cap.wav"));
    let mut rt = service_runtime(&base);

    let data = call_ok(
        &mut rt,
        "s1",
        command::COMMAND_INTENT_OP,
        command_params(
            command::JOB_TARGET,
            command::ACTION_SELECT,
            json!({"row": 0}),
        ),
    );
    assert_eq!(data["status"], "applied");
    assert_eq!(data["job_id"], job_id.as_str());

    let err = call_err(
        &mut rt,
        "s2",
        command::COMMAND_INTENT_OP,
        command_params(
            command::JOB_TARGET,
            command::ACTION_SELECT,
            json!({"row": 1}),
        ),
    );
    assert_eq!(err.code, codes::INVALID_PARAMS);
}

#[test]
fn command_resume_starts_the_job_and_replies_accepted() {
    let dir = temp_dir("command-resume");
    let base = dir.join("jobs");
    let job_id = common::make_job(&base, &dir.join("cap.wav"));
    let mut rt = service_runtime(&base);

    let spawn = call_ok(
        &mut rt,
        "r1",
        command::COMMAND_INTENT_OP,
        command_params(
            command::JOB_TARGET,
            command::ACTION_RESUME,
            json!({"job_id": job_id.as_str()}),
        ),
    );
    assert!(spawn.get("job").and_then(Value::as_u64).is_some());
    assert!(spawn.get("status").is_none(), "accepted carries no status");
    let (_, state, data, error) = wait_job(&mut rt);
    assert_eq!(state, JobState::Finished, "resume failed: {error:?}");
    assert_eq!(data.unwrap()["job_id"], job_id.as_str());
}

#[test]
fn command_job_create_fields_accumulate_a_draft_and_run() {
    let dir = temp_dir("command-job-create-run");
    let base = dir.join("jobs");
    let wav = wav_path(&dir);
    let second_wav = dir.join("second.wav");
    std::fs::copy(&wav, &second_wav).unwrap();
    let config = dir.join("config.json");
    std::fs::write(&config, r#"{"form_marker": true}"#).unwrap();
    let input_id = InputId::new();
    let mut rt = service_runtime(&base);

    let added = call_ok(
        &mut rt,
        "f-add",
        command::COMMAND_INTENT_OP,
        form_command(
            command::JOB_CREATE_ADD_INPUT_KEY,
            command::ACTION_JOB_CREATE_ADD_INPUT,
            json!(null),
        ),
    );
    assert_eq!(added["status"], "applied");
    assert_eq!(added["input_count"], 2);

    for (id, command_params) in [
        (
            "f-path0",
            form_input_command(0, "path", &wav.display().to_string()),
        ),
        ("f-role0", form_input_command(0, "role", "capture_bug")),
        (
            "f-id0",
            form_input_command(0, "input_id", input_id.as_str()),
        ),
        (
            "f-path1",
            form_input_command(1, "path", &second_wav.display().to_string()),
        ),
        ("f-role1", form_input_command(1, "role", "source_asset")),
        (
            "f-stages",
            form_command(
                command::JOB_CREATE_STAGES_KEY,
                command::ACTION_JOB_CREATE_SET_FIELD,
                json!({"value": "ingest"}),
            ),
        ),
        (
            "f-config",
            form_command(
                command::JOB_CREATE_CONFIG_KEY,
                command::ACTION_JOB_CREATE_SET_FIELD,
                json!({"value": config.display().to_string()}),
            ),
        ),
    ] {
        let data = call_ok(&mut rt, id, command::COMMAND_INTENT_OP, command_params);
        assert_eq!(data["status"], "applied", "{id}");
    }

    let spawn = call_ok(
        &mut rt,
        "f-run",
        command::COMMAND_INTENT_OP,
        form_command(
            command::JOB_CREATE_RUN_KEY,
            command::ACTION_JOB_CREATE_RUN,
            json!(null),
        ),
    );
    assert!(spawn.get("job").and_then(Value::as_u64).is_some());
    assert!(spawn.get("status").is_none(), "run ack carries no status");
    let (_, state, data, error) = wait_job(&mut rt);
    assert_eq!(
        state,
        JobState::Finished,
        "job create run failed: {error:?}"
    );
    let job_id = data.unwrap()["job_id"].as_str().unwrap().to_string();

    let inspected = call_ok(
        &mut rt,
        "f-inspect",
        "al.job.inspect",
        json!({"job_id": job_id}),
    );
    let manifest = &inspected["manifest"];
    assert_eq!(manifest["inputs"].as_array().unwrap().len(), 2);
    assert_eq!(manifest["inputs"][0]["input_id"], input_id.as_str());
    assert_eq!(manifest["inputs"][0]["role"], "capture_bug");
    assert_eq!(manifest["inputs"][1]["role"], "source_asset");
    let stages = manifest["stages"].as_array().unwrap();
    assert_eq!(stages.len(), 1);
    assert_eq!(stages[0]["stage"], "ingest");
    assert_eq!(stages[0]["status"], "completed");
    assert_eq!(manifest["config"]["form_marker"], true);

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn command_job_create_rejects_invalid_role_stage_input_id_and_incomplete_draft() {
    let dir = temp_dir("command-job-create-invalid");
    let base = dir.join("jobs");
    let wav = wav_path(&dir);
    let mut rt = service_runtime(&base);

    let err = call_err(
        &mut rt,
        "i-run-empty",
        command::COMMAND_INTENT_OP,
        form_command(
            command::JOB_CREATE_RUN_KEY,
            command::ACTION_JOB_CREATE_RUN,
            json!(null),
        ),
    );
    assert_eq!(err.code, codes::INVALID_PARAMS);
    assert!(err.message.contains("path is required"), "{}", err.message);

    let data = call_ok(
        &mut rt,
        "i-path",
        command::COMMAND_INTENT_OP,
        form_input_command(0, "path", &wav.display().to_string()),
    );
    assert_eq!(data["status"], "applied");
    let data = call_ok(
        &mut rt,
        "i-role-valid",
        command::COMMAND_INTENT_OP,
        form_input_command(0, "role", "capture_bug"),
    );
    assert_eq!(data["status"], "applied");

    for (id, command_params, expected) in [
        (
            "i-role",
            form_input_command(0, "role", "source_reference"),
            "unknown input role",
        ),
        (
            "i-id",
            form_input_command(0, "input_id", "not-an-input-id"),
            "invalid input_id",
        ),
        (
            "i-row",
            form_input_command(7, "path", &wav.display().to_string()),
            "outside 1 rows",
        ),
        (
            "i-stages",
            form_command(
                command::JOB_CREATE_STAGES_KEY,
                command::ACTION_JOB_CREATE_SET_FIELD,
                json!({"value": "ingest,nope"}),
            ),
            "unknown stage",
        ),
    ] {
        let err = call_err(&mut rt, id, command::COMMAND_INTENT_OP, command_params);
        assert_eq!(err.code, codes::INVALID_PARAMS, "{id}");
        assert!(err.message.contains(expected), "{id}: {}", err.message);
    }

    // 不正 role は draft に残り、以前の正常値で run できない。
    let err = call_err(
        &mut rt,
        "i-run-invalid",
        command::COMMAND_INTENT_OP,
        form_command(
            command::JOB_CREATE_RUN_KEY,
            command::ACTION_JOB_CREATE_RUN,
            json!(null),
        ),
    );
    assert!(
        err.message.contains("unknown input role"),
        "{}",
        err.message
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn command_job_create_rejects_role_delimiter_injection_at_run_time() {
    let dir = temp_dir("command-job-create-injection");
    let base = dir.join("jobs");
    let mut rt = service_runtime(&base);
    // `capture_bug:C` + `\x.wav` を連結すると `capture_bug:C:\x.wav` となり、
    // `<role>:<path>` parser には valid に見える delimiter injection。
    // field 更新時点でも run 時点でも拒否されなければならない。
    let err = call_err(
        &mut rt,
        "inj-role",
        command::COMMAND_INTENT_OP,
        form_input_command(0, "role", "capture_bug:C"),
    );
    assert!(
        err.message.contains("unknown input role"),
        "{}",
        err.message
    );
    let data = call_ok(
        &mut rt,
        "inj-path",
        command::COMMAND_INTENT_OP,
        form_input_command(0, "path", "\\x.wav"),
    );
    assert_eq!(data["status"], "applied");
    let err = call_err(
        &mut rt,
        "inj-run",
        command::COMMAND_INTENT_OP,
        form_command(
            command::JOB_CREATE_RUN_KEY,
            command::ACTION_JOB_CREATE_RUN,
            json!(null),
        ),
    );
    assert!(
        err.message.contains("unknown input role"),
        "the injected role must not run: {}",
        err.message
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn job_create_run_rejects_a_second_run_until_the_job_spec_is_released() {
    let dir = temp_dir("command-job-create-double-run");
    let base = dir.join("jobs");
    let wav = wav_path(&dir);
    let mut service = AlGuiService::with_base_dir(&base);
    let data = DataRegistry::new();
    let mut ctx = ServiceContext {
        data: &data,
        origin: None,
    };
    for params in [
        form_input_command(0, "path", &wav.display().to_string()),
        form_input_command(0, "role", "capture_bug"),
        form_command(
            command::JOB_CREATE_STAGES_KEY,
            command::ACTION_JOB_CREATE_SET_FIELD,
            json!({"value": "ingest"}),
        ),
    ] {
        let outcome = service
            .call(command::COMMAND_INTENT_OP, &params, &mut ctx)
            .expect("field command");
        assert!(matches!(outcome, CallOutcome::Result(_)));
    }

    let run = || {
        form_command(
            command::JOB_CREATE_RUN_KEY,
            command::ACTION_JOB_CREATE_RUN,
            json!(null),
        )
    };
    let first = service
        .call(command::COMMAND_INTENT_OP, &run(), &mut ctx)
        .expect("first run");
    assert!(matches!(first, CallOutcome::Job(_)));
    let err = service
        .call(command::COMMAND_INTENT_OP, &run(), &mut ctx)
        .expect_err("the in-flight form run must reject a second run");
    assert_eq!(err.code, codes::INVALID_PARAMS);
    assert!(err.message.contains("already running"), "{}", err.message);

    drop(first);
    let second = service
        .call(command::COMMAND_INTENT_OP, &run(), &mut ctx)
        .expect("the claim is released when the spec is dropped");
    assert!(matches!(second, CallOutcome::Job(_)));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn command_tab_select_applies_an_in_range_index_and_rejects_the_rest() {
    let dir = temp_dir("command-tab-select");
    let base = dir.join("jobs");
    common::make_job(&base, &dir.join("cap.wav"));
    let mut rt = service_runtime(&base);

    let data = call_ok(
        &mut rt,
        "t1",
        command::COMMAND_INTENT_OP,
        command_params(
            command::DESKTOP_TARGET,
            command::ACTION_TAB_SELECT,
            json!({"index": 1}),
        ),
    );
    assert_eq!(data["status"], "applied");
    assert_eq!(data["index"], 1);

    for (id, target, params) in [
        ("t2", command::DESKTOP_TARGET, json!({"index": TAB_COUNT})),
        ("t3", command::DESKTOP_TARGET, json!({})),
        ("t4", command::JOB_TARGET, json!({"index": 1})),
    ] {
        let err = call_err(
            &mut rt,
            id,
            command::COMMAND_INTENT_OP,
            command_params(target, command::ACTION_TAB_SELECT, params),
        );
        assert_eq!(err.code, codes::INVALID_PARAMS, "{id}");
    }
}

#[test]
fn command_workspace_tab_select_applies_an_in_range_index_and_rejects_the_rest() {
    let dir = temp_dir("command-ws-tab-select");
    let base = dir.join("jobs");
    common::make_job(&base, &dir.join("cap.wav"));
    let mut rt = service_runtime(&base);

    let data = call_ok(
        &mut rt,
        "w1",
        command::COMMAND_INTENT_OP,
        command_params(
            command::WORKSPACE_TARGET,
            command::ACTION_TAB_SELECT,
            json!({"index": 2}),
        ),
    );
    assert_eq!(data["status"], "applied");
    assert_eq!(data["index"], 2);

    for (id, target, params) in [
        (
            "w2",
            command::WORKSPACE_TARGET,
            json!({"index": WORKSPACE_TAB_COUNT}),
        ),
        ("w3", command::WORKSPACE_TARGET, json!({})),
        ("w4", command::JOB_TARGET, json!({"index": 1})),
        ("w5", "al.unknown", json!({"index": 1})),
    ] {
        let err = call_err(
            &mut rt,
            id,
            command::COMMAND_INTENT_OP,
            command_params(target, command::ACTION_TAB_SELECT, params),
        );
        assert_eq!(err.code, codes::INVALID_PARAMS, "{id}");
    }

    // `al.desktop` の tab-select は別 index 空間として独立に受理される。
    let data = call_ok(
        &mut rt,
        "w6",
        command::COMMAND_INTENT_OP,
        command_params(
            command::DESKTOP_TARGET,
            command::ACTION_TAB_SELECT,
            json!({"index": 1}),
        ),
    );
    assert_eq!(data["status"], "applied");
}

#[test]
fn command_seek_commit_applies_and_lifecycle_gestures_do_not_apply() {
    let dir = temp_dir("command-seek");
    let base = dir.join("jobs");
    let mut rt = service_runtime(&base);

    let data = call_ok(
        &mut rt,
        "g1",
        command::COMMAND_INTENT_OP,
        gesture_params("commit", command::TIMELINE_SEEK_TARGET, 42.5),
    );
    assert_eq!(data["status"], "applied");
    assert_eq!(data["position_s"], 42.5);

    for (id, kind) in [("g2", "begin"), ("g3", "preview"), ("g4", "cancel")] {
        let data = call_ok(
            &mut rt,
            id,
            command::COMMAND_INTENT_OP,
            gesture_params(kind, command::TIMELINE_SEEK_TARGET, 43.0),
        );
        assert!(
            data.get("status").is_none(),
            "{kind} must not apply product state: {data:?}"
        );
    }

    for (id, plain) in [("g5", -1.0), ("g6", f64::NAN)] {
        let err = call_err(
            &mut rt,
            id,
            command::COMMAND_INTENT_OP,
            gesture_params("commit", command::TIMELINE_SEEK_TARGET, plain),
        );
        assert_eq!(err.code, codes::INVALID_PARAMS, "{id}");
    }
}

#[test]
fn command_timeline_zoom_applies_with_duration_and_rejects_invalid_input() {
    let dir = temp_dir("command-zoom");
    let base = dir.join("jobs");
    let mut rt = service_runtime(&base);

    for (id, action) in [
        ("z1", command::ACTION_ZOOM_IN),
        ("z2", command::ACTION_ZOOM_OUT),
        ("z3", command::ACTION_ZOOM_RESET),
    ] {
        let data = call_ok(
            &mut rt,
            id,
            command::COMMAND_INTENT_OP,
            command_params(
                command::TIMELINE_TARGET,
                action,
                json!({"duration_s": 30.0}),
            ),
        );
        assert_eq!(data["status"], "applied");
        assert_eq!(data["action"], action);
        assert_eq!(data["duration_s"], 30.0);
    }

    for (id, params) in [
        ("z4", json!({})),
        ("z5", json!({"duration_s": 0.0})),
        ("z6", json!({"duration_s": f64::INFINITY})),
    ] {
        let err = call_err(
            &mut rt,
            id,
            command::COMMAND_INTENT_OP,
            command_params(command::TIMELINE_TARGET, command::ACTION_ZOOM_IN, params),
        );
        assert_eq!(err.code, codes::INVALID_PARAMS, "{id}");
    }
}

#[test]
fn command_rejects_unknown_targets_and_actions() {
    let dir = temp_dir("command-reject");
    let base = dir.join("jobs");
    let mut rt = service_runtime(&base);

    let err = call_err(
        &mut rt,
        "x1",
        command::COMMAND_INTENT_OP,
        command_params("al.ds", command::ACTION_SELECT, json!({"row": 0})),
    );
    assert_eq!(err.code, codes::INVALID_PARAMS);
    let err = call_err(
        &mut rt,
        "x2",
        command::COMMAND_INTENT_OP,
        command_params(command::JOB_TARGET, "explode", json!({})),
    );
    assert_eq!(err.code, codes::INVALID_PARAMS);
}

#[test]
fn spectrogram_rejects_invalid_sample_rate_before_viewport_conversion() {
    let dir = al_testkit::temp::TempDir::new("al-spectrogram-rate");
    let jobs = al_service::JobService::new(dir.join("jobs"));
    let id = common::make_job(&dir.join("jobs"), &dir.join("cap.wav"));
    let root = jobs.dataset_dir(&id);
    let input = jobs.inspect(&id).unwrap().manifest.inputs[0]
        .input_id
        .as_str()
        .to_owned();
    let session = al_service::DatasetSession::open(&root).unwrap();
    let mut rt = runtime();
    let opened = call_ok(&mut rt, "open", "al.ds.open", json!({"root":root}));
    let seconds = json!({"session":opened["session"],"input_id":input,
        "start_s":0.0, "end_s":0.03, "rows":4, "cols":4});
    let frames = json!({"session":opened["session"],"input_id":input,
        "frame_start":0, "frame_end":2, "rows":4, "cols":4});
    let op = "al.view.spectrogram";
    let rate = call_ok(&mut rt, "good", op, seconds.clone());
    assert_eq!(rate["meta"]["sample_rate"], 48_000);
    let path = root.join("inputs").join(format!("{input}.metadata.json"));
    let original = std::fs::read(&path).unwrap();
    let mut metadata: Value = serde_json::from_slice(&original).unwrap();
    for invalid in [
        json!(0),
        json!(u64::from(u32::MAX) + 1),
        json!(u64::from(u32::MAX) + 2),
        json!(-1),
        json!(44_100.5),
        json!("48000"),
        Value::Null,
    ] {
        metadata["audio"]["sample_rate"] = invalid;
        std::fs::write(&path, serde_json::to_vec(&metadata).unwrap()).unwrap();
        for params in [&seconds, &frames] {
            let err = call_err(&mut rt, "bad-rate", op, params.clone());
            assert_eq!(err.code, "io");
            assert!(err.message.contains("sample_rate"));
        }
        let err = al_service::DatasetSpectrum::open(session.reader().clone(), &input, 0)
            .err()
            .expect("invalid spectrum metadata");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }
    metadata["audio"]
        .as_object_mut()
        .unwrap()
        .remove("sample_rate");
    std::fs::write(&path, serde_json::to_vec(&metadata).unwrap()).unwrap();
    assert_eq!(call_err(&mut rt, "missing", op, seconds).code, "io");
    std::fs::write(&path, original).unwrap();
    assert_eq!(
        call_ok(&mut rt, "recovered", op, frames)["meta"]["sample_rate"],
        48_000
    );
}
