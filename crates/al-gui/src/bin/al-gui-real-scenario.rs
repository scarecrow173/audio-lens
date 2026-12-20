//! `al-gui-real-scenario`: AudioLens 製品 GUI の実 OS E2E lane
//! (Issue #219 — `scarecrow173/ruviform#631` の consumer 側接続)。
//!
//! 製品 `ViewSpec`(`desktop_screen`/`source_screen` — `al-desktop`
//! と同じ `ViewHost`/`ViewMount` 経路)を `RealOsGuiTest::run` の
//! 実 OS window へ in-process mount し、driver-neutral scenario
//! (`tests/common/scenario.rs` の共有 helper)を
//! `run_scenario`/`ScenarioSpec` 経由で `ScenarioDriver::RealOs`
//! として実行する。real OS 入力は `os_*` 系、pixel 証拠は
//! `capture_frame`(`VisualGuiTest`)のみを使い、semantic dispatch
//! を実入力証拠へ昇格しない。
//!
//! - 通常実行: 実 window を開き、全 case の `ScenarioReport` を
//!   JSONL(`run` header + `case` 行)で `--out <path>` または
//!   stdout へ出力する。`Fail` verdict がある場合のみ exit 1。
//!   `NotRun`/`Unsupported`/`Blocked` は正直な記録であり lane
//!   失敗ではない(POLICIES §2.1/§4)。
//! - `--blocked-probe`: window を開かず、catalog 全 case を
//!   `NotRun` + `observed.environment_blocked` で決定的に出力し、
//!   report 形状の自己検査(全件 NotRun・`environment_kind` が
//!   `real-window` を主張しない)に違反があれば exit 1。
//! - 非対話・headless host では `RealOsGuiTest::run` が
//!   `UiError::Host` で失敗し、全 case が同じ fail-closed 形状で
//!   記録される。実走 Pass 証拠は interactive Windows desktop
//!   session 前提の opt-in lane(`mise run test-ui-gpui-real`)で
//!   しか得られない — 本 bin は Issue #219 を close しない。
//!
//! test-only bin — `gpui-real` feature 指定時のみ build され、
//! 製品配布には含めない(POLICIES §2.1)。

// `gpui-test`(simulated adapter)と `gpui-real`(real OS adapter)は
// 同一 session で同居不可(ruviform-ui-gpui の注記: test platform が
// OS surface を stub する)。feature 組合せ自体を compile error で
// 排他する。
#[cfg(all(feature = "gpui-test", feature = "gpui-real"))]
compile_error!(
    "gpui-test and gpui-real are mutually exclusive: the gpui-test \
     platform stubs the OS surface, so a real-window session cannot \
     produce honest pixel/input evidence while it is enabled"
);

#[path = "../../tests/common/mod.rs"]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use al_core::{InputRole, JobId, StageKind, StageStatus};
use al_gui::command;
use al_gui::view::desktop::{DESKTOP_KEY, desktop_screen_with_form};
use al_gui::view::screen::{SEEK_KEY, SEEK_TARGET};
use al_gui::{AlGuiService, DesktopSession};
use al_service::jobs::JobService;
use al_testkit::temp::TempDir;
use common::production::{ProductionTimeline, route_seek_intents_with_receipts};
use common::scenario::{
    DatasetWorkspace, al_view, command_actions, dataset_workspace, dataset_workspace_cells,
    dataset_workspace_scenario, desktop_jobs_scenario, production_timeline_scenario,
};
use common::scenario_catalog::{
    EXPECTED_SCENARIO_CASE_COUNT, SCENARIO_CATALOG, ScenarioCatalogCase,
};
use ruviform_ui::behavior::CommandIntent;
use ruviform_ui::ipc::JobState;
use ruviform_ui::view::{AttachEpochAllocator, ComponentKey, ViewHost, ViewSpec};
use ruviform_ui::{
    CloseDecision, DataRegistry, DriverEvent, Event, Intent, UiRuntime, WindowDriver, WindowId,
    WindowLifecycle, WindowSpec,
};
use ruviform_ui_gpui::os_ime::{ImeDelivery, OsImeOutcome};
use ruviform_ui_gpui::os_input::{OsInputOutcome, OsKey, PreflightScope, cursor_position};
use ruviform_ui_gpui::{
    RealOsGuiTest, RealWindowMount, RealWindowOptions, ViewMount, WindowLifecycleEvent,
};
use ruviform_ui_test::{
    CaptureOutcome, CaseId, FakeDriver, GuiAction, MintedIntent, RunId, ScenarioCapability,
    ScenarioDriver, ScenarioError, ScenarioId, ScenarioOutcome, ScenarioReport, ScenarioSpec,
    ScenarioTarget, ScenarioVerdict, SemanticGuiTest, TargetQuery, VisualGuiTest, run_scenario,
    settle_until,
};
use serde_json::{Map, Value, json};

/// JSONL `run_id` — AL consumer namespace。
const RUN_ID: &str = "al219-gui-real-e2e";
/// live lane 名(mise task `test-ui-gpui-real` と対応)。
const LANE_REAL: &str = "test-ui-gpui-real";
/// headless blocked-probe lane 名(mise task `test-ui-gpui-real-headless`)。
const LANE_HEADLESS: &str = "test-ui-gpui-real-headless";

/// lane catalog の 1 行。正本は `tests/common/scenario_catalog.rs` で、
/// al-ctl も同じ表を compile 時に取り込む。ここに静的複写を置かない。
type LaneCase = ScenarioCatalogCase;

/// 実行順の catalog。blocked-probe の件数・id 検査もこの表が正本。
const CASES: &[LaneCase] = SCENARIO_CATALOG;

// live path の behavior 定数は catalog へ id を複写せず、実行順 index で
// 参照する。順序そのものは `scenario_real.rs` の独立 oracle が pin する。
const CASE_DESKTOP_JOBS: &LaneCase = &CASES[0];
const CASE_SOURCE_SEEK: &LaneCase = &CASES[1];
const CASE_DATASET_WORKSPACE: &LaneCase = &CASES[2];
const CASE_PREFLIGHT: &LaneCase = &CASES[3];
const CASE_POINTER_SEEK: &LaneCase = &CASES[4];
const CASE_KEYBOARD_SEEK: &LaneCase = &CASES[5];
const CASE_JOB_CREATE_TEXT: &LaneCase = &CASES[6];
const CASE_JOB_CREATE_IME: &LaneCase = &CASES[7];
const CASE_CAPTURE_DESKTOP: &LaneCase = &CASES[8];
const CASE_CAPTURE_SOURCE: &LaneCase = &CASES[9];
const CASE_WINDOW_CLOSE: &LaneCase = &CASES[10];

/// shared catalog の string capability を ruviform の型付き capability へ
/// 写像する。未知値は `catalog_definition_violations` が実行前に拒否する。
fn scenario_capability(name: &str) -> Option<ScenarioCapability> {
    match name {
        "SemanticAction" => Some(ScenarioCapability::SemanticAction),
        "SemanticTextEntry" => Some(ScenarioCapability::SemanticTextEntry),
        "SimulatedPointerOrKeyboard" => Some(ScenarioCapability::SimulatedPointerOrKeyboard),
        "RealOsPointerOrKeyboard" => Some(ScenarioCapability::RealOsPointerOrKeyboard),
        "Ime" => Some(ScenarioCapability::Ime),
        "VisualCapture" => Some(ScenarioCapability::VisualCapture),
        "MultiWindow" => Some(ScenarioCapability::MultiWindow),
        "NativePluginDock" => Some(ScenarioCapability::NativePluginDock),
        "OutOfProcessPluginHost" => Some(ScenarioCapability::OutOfProcessPluginHost),
        _ => None,
    }
}

fn required_capabilities(case: &LaneCase) -> BTreeSet<ScenarioCapability> {
    case.required
        .iter()
        .map(|name| {
            scenario_capability(name).expect("catalog validation rejects unknown capabilities")
        })
        .collect()
}

fn main() -> ExitCode {
    let mut out: Option<PathBuf> = None;
    let mut blocked_probe = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => {
                // Never consume --blocked-probe as a filename and fall
                // through to live_reports. Qualify dash names with ./.
                let Some(path) = args.next().filter(|p| !p.is_empty() && !p.starts_with('-'))
                else {
                    eprintln!("al-gui-real-scenario: --out requires a path");
                    return ExitCode::from(2);
                };
                out = Some(PathBuf::from(path));
            }
            "--blocked-probe" => blocked_probe = true,
            other => {
                eprintln!("al-gui-real-scenario: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    let definition_violations = catalog_definition_violations();
    if !definition_violations.is_empty() {
        for violation in &definition_violations {
            eprintln!("al-gui-real-scenario: catalog violation: {violation}");
        }
        return ExitCode::FAILURE;
    }

    let repo_sha = repo_sha();
    let (reports, lane) = if blocked_probe {
        (
            blocked_reports(
                &repo_sha,
                "blocked-probe: deterministic self-check — no real session opened",
                LANE_HEADLESS,
                json!({ "real_window_session": "not_started" }),
            ),
            LANE_HEADLESS,
        )
    } else {
        (live_reports(&repo_sha), LANE_REAL)
    };
    let jsonl = render_jsonl(RUN_ID, lane, repo_sha.as_deref(), &reports);

    let write_result = if let Some(path) = &out {
        std::fs::write(path, &jsonl).map_err(|e| format!("{}: {e}", path.display()))
    } else {
        print!("{jsonl}");
        std::io::stdout().flush().map_err(|e| e.to_string())
    };
    if let Err(error) = write_result {
        eprintln!("al-gui-real-scenario: cannot write output: {error}");
        return ExitCode::FAILURE;
    }

    let mut violations = report_catalog_violations(&reports);
    if blocked_probe {
        violations.extend(blocked_probe_violations(&reports));
    }
    if !violations.is_empty() {
        for violation in &violations {
            eprintln!("al-gui-real-scenario: catalog/report violation: {violation}");
        }
        return ExitCode::FAILURE;
    }

    // `NotRun`/`Unsupported`/`Blocked` は正直な記録であり lane 失敗
    // ではない。`Fail` verdict(契約違反・実測 oracle 不成立)のみ exit 1。
    if reports
        .iter()
        .any(|report| report.verdict == ScenarioVerdict::Fail)
    {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

// ---------------------------------------------------------------------
// live session
// ---------------------------------------------------------------------

/// desktop / source 両画面の `ViewSpec` を 1 session・2 window に
/// mount して全 case を実行する。session 開始失敗(headless host 等)
/// は全 case `NotRun` + `environment_blocked` の fail-closed 記録へ
/// 写す — 実行していないものを Pass にしない。
fn live_reports(repo_sha: &Option<String>) -> Vec<ScenarioReport> {
    // job create real-input case が使う production service/session と
    // 同じ base の desktop spec を mount する。fixture の `TempDir` は
    // session 終了まで `JobCreateFixture` 内で生存する。dataset
    // workspace fixture も同様に `DatasetWorkspace.dir` で job/dataset
    // 基底を保持する。
    let mut job_create_fixture = JobCreateFixture::new();
    let job_id = job_create_fixture.initial_job_id.clone();
    let desktop_view = job_create_fixture.screen();
    // source window には長尺 production fixture の desktop projection を
    // mount する。semantic/OS input から発行された intent は scene 内の
    // static spec に留めず、同じ fixture の production service/session へ
    // routing して viewport payload を oracle にする。
    let mut timeline_fixture = ProductionTimeline::new(30);
    let dataset_fixture = dataset_workspace();
    let environment = environment_json("real-window", repo_sha, LANE_REAL);

    let mounts = vec![
        RealWindowMount {
            window: WindowSpec::default(),
            view: view_mount(desktop_view),
        },
        RealWindowMount {
            window: WindowSpec::default(),
            view: view_mount(timeline_fixture.visible_workspace_screen()),
        },
        RealWindowMount {
            window: WindowSpec::default(),
            view: view_mount(dataset_fixture.spec.clone()),
        },
    ];

    let outcome = RealOsGuiTest::run(mounts, RealWindowOptions::default(), |gui| {
        run_live_cases(
            gui,
            &environment,
            &job_id,
            &dataset_fixture,
            &mut timeline_fixture,
            &mut job_create_fixture,
            repo_sha,
        )
    });

    match outcome {
        Ok(mut reports) => {
            for report in &mut reports {
                if report.cleanup.is_none() {
                    report.cleanup = Some(json!({}));
                }
                if let Some(cleanup) = report.cleanup.as_mut().and_then(Value::as_object_mut) {
                    cleanup
                        .entry("real_window_session".to_string())
                        .or_insert(json!("closed"));
                    cleanup.entry("windows".to_string()).or_insert(json!(3));
                }
            }
            reports
        }
        Err(error) => blocked_reports(
            repo_sha,
            &format!("real-window session could not start: {error}"),
            LANE_REAL,
            json!({ "real_window_session": "not_started" }),
        ),
    }
}

/// `al-desktop` の `mount_host` / `scenario_gpui` の `mount_gpui` と
/// 同じ形: `ViewHost` を production view instance id(`AL_VIEW = 1`)
/// で組み立てて `ViewMount` にする。
fn view_mount(spec: ViewSpec) -> ViewMount {
    let mut host = ViewHost::new(al_view(), AttachEpochAllocator::new().mint());
    host.mount(spec).expect("al view spec mounts");
    host.drain_events();
    ViewMount { host, theme: None }
}

// ---------------------------------------------------------------------
// job-create production fixture
// ---------------------------------------------------------------------

/// job-create real-input case が使う production `DesktopSession`。
/// visible real window とは別に、session が配送したい event を capture-only
/// `FakeDriver` で回収し、case が同じ event を visible view へ `post_event`
/// する。入力注入は semantic shortcut ではなく real OS path だけを使う。
struct JobCreateFixture {
    /// job/input fixture の tempdir。session 終了まで保持する。
    #[expect(dead_code)]
    dir: TempDir,
    /// job base dir。
    base: PathBuf,
    /// form へ type する synthetic wav input。
    wav: PathBuf,
    /// desktop の初期選択 job(fixture 画面の既存行)。
    initial_job_id: JobId,
    /// production reducer/validation/run tracker を持つ session。
    session: DesktopSession,
    /// session delivery の capture-only driver。real window ではない。
    driver: FakeDriver,
}

impl JobCreateFixture {
    fn new() -> Self {
        let dir = TempDir::new("al-real-job-create");
        let base = dir.join("jobs");
        let wav = dir.join("cap.wav");
        let initial_job_id = common::make_job_seconds(&base, &wav, 1);
        let mut runtime = UiRuntime::new(DataRegistry::new());
        runtime
            .register_service(AlGuiService::with_base_dir(&base))
            .expect("job-create service registers");
        let mut session = DesktopSession::new(runtime);
        session.set_selected_job(Some(initial_job_id.clone()));
        Self {
            dir,
            base,
            wav,
            initial_job_id,
            session,
            driver: FakeDriver::new(),
        }
    }

    /// production composition root と同じ射影入力で desktop を再射影する。
    fn screen(&self) -> ViewSpec {
        desktop_screen_with_form(
            Some(&self.base),
            self.session.selected_job(),
            self.session.timeline(),
            self.session.job_create_projection(),
        )
    }

    /// binding-minted intent を production session へ送り、session が
    /// delivery した event と再射影 spec を返す。
    fn route_minted(
        &mut self,
        window: WindowId,
        minted: &[MintedIntent],
    ) -> (Vec<Event>, Option<ViewSpec>) {
        self.ensure_window(window);
        let mut events = Vec::new();
        for minted in minted {
            let intent = Intent::new(
                minted.command_id.clone(),
                command::COMMAND_INTENT_OP,
                json!({
                    "command_id": minted.command_id,
                    "expect_receipt": minted.expect_receipt,
                    "intent": serde_json::to_value(&minted.intent).expect("command intent serializes"),
                }),
            );
            let before = self.driver.delivered().len();
            self.session.handle(
                DriverEvent::Windowed {
                    window,
                    event: WindowLifecycle::Action(intent),
                },
                &mut self.driver,
            );
            events.extend(
                self.driver.delivered()[before..]
                    .iter()
                    .filter(|(w, _)| *w == window)
                    .map(|(_, event)| event.clone()),
            );
        }
        let update = self.session.take_projection_dirty().then(|| self.screen());
        (events, update)
    }

    /// runtime job mailbox を 1 tick drain し、delivery event と再射影
    /// spec を返す。worker thread の完了を待つ polling は case 側が行う。
    fn pump_jobs(&mut self, window: WindowId) -> (Vec<Event>, Option<ViewSpec>) {
        self.ensure_window(window);
        let before = self.driver.delivered().len();
        self.session.handle(DriverEvent::Tick, &mut self.driver);
        let events = self.driver.delivered()[before..]
            .iter()
            .filter(|(w, _)| *w == window)
            .map(|(_, event)| event.clone())
            .collect();
        let update = self.session.take_projection_dirty().then(|| self.screen());
        (events, update)
    }

    fn has_running_jobs(&self) -> bool {
        self.session.runtime().has_running_jobs()
    }

    fn ensure_window(&mut self, window: WindowId) {
        while self
            .driver
            .windows()
            .iter()
            .map(|w| w.get())
            .max()
            .unwrap_or(0)
            < window.get()
        {
            self.driver
                .create_window(&WindowSpec::default())
                .expect("capture window creates");
        }
        if !self.driver.ready(window) {
            self.driver.inject(DriverEvent::Windowed {
                window,
                event: WindowLifecycle::Ready,
            });
            self.driver.pump(&mut |_, _| {});
        }
    }
}

fn event_jsons(events: &[Event]) -> Vec<Value> {
    events
        .iter()
        .map(|event| serde_json::to_value(event).unwrap_or_else(|_| json!({"serialize": "error"})))
        .collect()
}

/// production session が返した event を visible view の receipt inbox へ
/// 返し、reducer が dirty にした projection は同じ window へ再適用する。
/// `update_view` は generation を進めない(既存 seek case と同じ契約)。
fn route_job_create_intents(
    gui: &mut RealOsGuiTest,
    fixture: &mut JobCreateFixture,
    window: WindowId,
    target: &ScenarioTarget,
    minted: &[MintedIntent],
) -> Result<(Vec<Event>, bool), ScenarioError> {
    let (events, update) = fixture.route_minted(window, minted);
    for event in &events {
        gui.post_event(target, event)?;
    }
    let reprojected = update.is_some();
    if let Some(spec) = update {
        gui.update_view(window, spec)?;
    }
    gui.settle()?;
    Ok((events, reprojected))
}

fn pump_job_create_jobs(
    gui: &mut RealOsGuiTest,
    fixture: &mut JobCreateFixture,
    window: WindowId,
    target: &ScenarioTarget,
) -> Result<(Vec<Event>, bool), ScenarioError> {
    let (events, update) = fixture.pump_jobs(window);
    for event in &events {
        gui.post_event(target, event)?;
    }
    let reprojected = update.is_some();
    if let Some(spec) = update {
        gui.update_view(window, spec)?;
    }
    gui.settle()?;
    Ok((events, reprojected))
}

fn applied_receipt(events: &[Event], command_id: &str) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            Event::Result {
                id,
                ok: true,
                data: Some(data),
                ..
            } if id.as_str() == command_id
                && data.get("status").and_then(Value::as_str) == Some("applied")
        )
    })
}

fn error_receipt(events: &[Event], command_id: &str) -> Option<String> {
    events.iter().find_map(|event| match event {
        Event::Result {
            id,
            error: Some(error),
            ..
        } if id.as_str() == command_id => Some(error.message.clone()),
        _ => None,
    })
}

fn terminal_receipt(events: &[Event], command_id: &str) -> Option<u64> {
    events.iter().find_map(|event| match event {
        Event::Result {
            id,
            ok: true,
            data: Some(data),
            ..
        } if id.as_str() == command_id
            && data.get("status").and_then(Value::as_str) == Some("applied") =>
        {
            data.get("job").and_then(Value::as_u64)
        }
        _ => None,
    })
}

fn finished_job(events: &[Event]) -> Option<(u64, String)> {
    events.iter().find_map(|event| match event {
        Event::Job {
            job,
            state: JobState::Finished,
            data: Some(data),
            ..
        } => data
            .get("job_id")
            .and_then(Value::as_str)
            .map(|job_id| (*job, job_id.to_string())),
        _ => None,
    })
}

fn action_is(intent: &CommandIntent, target: &str, action: &str) -> bool {
    matches!(
        intent,
        CommandIntent::Action {
            target: actual_target,
            action: actual_action,
            ..
        } if actual_target == target && actual_action == action
    )
}

fn field_action_value(intent: &CommandIntent, expected: &str) -> bool {
    matches!(
        intent,
        CommandIntent::Action {
            action,
            params: Some(params),
            ..
        } if action == command::ACTION_JOB_CREATE_SET_FIELD
            && params.get("value").and_then(Value::as_str) == Some(expected)
    )
}

/// semantic tab 選択は画面配置の setup にだけ使い、real input の証拠へ
/// 昇格しない。発行された intent は production session へ流し、receipt
/// は visible view へ返す。
fn show_job_create_tab(
    gui: &mut RealOsGuiTest,
    fixture: &mut JobCreateFixture,
    window: WindowId,
) -> Result<Value, ScenarioError> {
    let desktop = ComponentKey::from(DESKTOP_KEY);
    let target =
        gui.resolve_target(&TargetQuery::new(window, al_view()).component(desktop.clone()))?;
    gui.perform(
        &target,
        GuiAction::SelectTab {
            key: desktop,
            index: 3,
        },
    )?;
    gui.settle()?;
    let minted = gui.drain_intents();
    let (events, reprojected) = route_job_create_intents(gui, fixture, window, &target, &minted)?;
    Ok(json!({
        "setup": "semantic-tab-select-not-real-input-evidence",
        "intent_count": minted.len(),
        "events": event_jsons(&events),
        "reprojected": reprojected,
    }))
}

/// Real OS input is asynchronous at the boundary this harness controls:
/// `SendInput` acceptance returns before the foreground window has
/// necessarily consumed the event. These bounded dwells keep pumping the
/// real app instead of sleeping once and reading a pre-input snapshot.
const REAL_CLICK_INPUT_SETTLE: Duration = Duration::from_millis(250);
const REAL_KEY_INPUT_SETTLE: Duration = Duration::from_millis(200);
const REAL_INPUT_POLL: Duration = Duration::from_millis(20);
const REAL_TEXT_INPUT_MAX_SETTLE: Duration = Duration::from_millis(2_000);
const CURSOR_STABLE_WINDOW: Duration = Duration::from_millis(120);
const CURSOR_STABLE_MAX_WAIT: Duration = Duration::from_millis(2_500);

struct CursorStability {
    stable: bool,
    samples: Vec<(i32, i32)>,
    elapsed_ms: u128,
    error: Option<String>,
}

impl CursorStability {
    fn evidence(&self) -> Value {
        json!({
            "stable": self.stable,
            "samples": self.samples,
            "sample_count": self.samples.len(),
            "elapsed_ms": self.elapsed_ms,
            "stable_window_ms": CURSOR_STABLE_WINDOW.as_millis(),
            "max_wait_ms": CURSOR_STABLE_MAX_WAIT.as_millis(),
            "error": self.error.as_deref(),
        })
    }
}

/// 物理入力 lane はユーザーと desktop を共有する。cursor が動いている
/// 間は click を注入せず、短い安定 window を待ち、contention が続く
/// 場合は fail-closed で止める。
fn sample_cursor_stability() -> CursorStability {
    let started = Instant::now();
    let mut stable_since = Instant::now();
    let mut last = None;
    let mut samples = Vec::new();
    let mut error = None;
    loop {
        match cursor_position() {
            Ok(position) => {
                if last != Some(position) {
                    last = Some(position);
                    stable_since = Instant::now();
                }
                samples.push(position);
                if samples.len() > 1 && stable_since.elapsed() >= CURSOR_STABLE_WINDOW {
                    return CursorStability {
                        stable: true,
                        samples,
                        elapsed_ms: started.elapsed().as_millis(),
                        error,
                    };
                }
            }
            Err(cursor_error) => {
                error = Some(cursor_error.to_string());
                break;
            }
        }
        if started.elapsed() >= CURSOR_STABLE_MAX_WAIT {
            break;
        }
        std::thread::sleep(REAL_INPUT_POLL);
    }
    CursorStability {
        stable: false,
        samples,
        elapsed_ms: started.elapsed().as_millis(),
        error,
    }
}

fn cursor_unstable_outcome(stability: &CursorStability) -> ScenarioOutcome {
    let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
    result.detail = Some(
        "cursor stability precondition unmet before real input; environment blocked".to_string(),
    );
    result.observed = Some(json!({
        "ops": {},
        "environment_blocked": true,
        "mouse_release": MouseRelease::NotPressed.as_str(),
        "cursor_stability": stability.evidence(),
    }));
    result
}

fn settle_real_os_input_until(
    gui: &mut RealOsGuiTest,
    budget: Duration,
    mut ready: impl FnMut(&RealOsGuiTest) -> Result<bool, ScenarioError>,
) -> Result<bool, ScenarioError> {
    let started = Instant::now();
    loop {
        gui.settle()?;
        if ready(gui)? {
            return Ok(true);
        }
        if started.elapsed() >= budget {
            return Ok(false);
        }
        std::thread::sleep(REAL_INPUT_POLL);
    }
}

fn settle_real_os_input(gui: &mut RealOsGuiTest, dwell: Duration) -> Result<(), ScenarioError> {
    settle_real_os_input_until(gui, dwell, |_| Ok(false))?;
    Ok(())
}

/// Drains while the real OS input batch settles. One fixed sleep followed
/// by one drain can split a single click/key batch across two cases when
/// the window thread is busy; those leftovers must belong to the case that
/// injected them, both for oracle correctness and for case isolation.
fn drain_real_os_input_intents(
    gui: &mut RealOsGuiTest,
    dwell: Duration,
) -> Result<Vec<MintedIntent>, ScenarioError> {
    let started = Instant::now();
    let mut intents = Vec::new();
    loop {
        gui.settle()?;
        intents.extend(gui.drain_intents());
        if started.elapsed() >= dwell {
            return Ok(intents);
        }
        std::thread::sleep(REAL_INPUT_POLL);
    }
}

fn text_input_settle_budget(text: &str) -> Duration {
    let per_char_ms = u64::try_from(text.encode_utf16().count())
        .unwrap_or(u64::MAX)
        .saturating_mul(5);
    Duration::from_millis(120_u64.saturating_add(per_char_ms)).min(REAL_TEXT_INPUT_MAX_SETTLE)
}

enum ClickedComponent {
    Complete {
        target: ScenarioTarget,
        key: ComponentKey,
        evidence: ClickEvidence,
    },
    Incomplete {
        outcome: ScenarioOutcome,
        mouse_release: MouseRelease,
    },
}

/// painted bounds から計算した座標へ aim し、1 component を fail-closed
/// click する。input/button/seek の区別は driver に無く、targetable
/// component 共通の物理 click 経路。注入前に cursor が物理入力で動い
/// ていないことを確認し、安定しなければ NotRun/environment_blocked
/// で止める。
fn click_component_frac(
    gui: &mut RealOsGuiTest,
    input_safe: &mut bool,
    window: WindowId,
    component: &str,
    frac: (f64, f64),
) -> Result<ClickedComponent, ScenarioError> {
    let key = ComponentKey::from(component);
    let target = gui.resolve_target(&TargetQuery::new(window, al_view()).component(key.clone()))?;
    let stability = if *input_safe {
        let stability = sample_cursor_stability();
        if !stability.stable {
            let mut outcome = cursor_unstable_outcome(&stability);
            outcome.targets = vec![target];
            return Ok(ClickedComponent::Incomplete {
                outcome,
                mouse_release: MouseRelease::NotPressed,
            });
        }
        Some(stability)
    } else {
        None
    };
    let mut context = RealClickContext {
        gui: &mut *gui,
        target: target.clone(),
        seek: key.clone(),
        frac,
    };
    let click = click_seek(
        input_safe,
        &mut context,
        |context| context.gui.window_os_foreground(context.target.window),
        |context, step| match step {
            ClickStep::Move => {
                context
                    .gui
                    .os_pointer_move_to(&context.target, &context.seek, context.frac)
            }
            ClickStep::Down => context.gui.os_mouse_down(&context.target),
            ClickStep::Up => context.gui.os_mouse_up(&context.target),
        },
    );
    match click {
        ClickSeek::Complete(mut evidence) => {
            if let Some(stability) = stability {
                evidence
                    .ops_json
                    .as_object_mut()
                    .expect("ops object")
                    .insert("cursor-stability".to_string(), stability.evidence());
            }
            settle_real_os_input(gui, REAL_CLICK_INPUT_SETTLE)?;
            Ok(ClickedComponent::Complete {
                target,
                key,
                evidence,
            })
        }
        ClickSeek::Incomplete {
            outcome,
            mouse_release,
        } => Ok(ClickedComponent::Incomplete {
            outcome,
            mouse_release,
        }),
    }
}

fn click_component(
    gui: &mut RealOsGuiTest,
    input_safe: &mut bool,
    window: WindowId,
    component: &str,
) -> Result<ClickedComponent, ScenarioError> {
    click_component_frac(gui, input_safe, window, component, (0.5, 0.5))
}

/// session 内で catalog 順に全 case を実行する。window は mount 順
/// (= `WindowId` 昇順、driver の `BTreeMap`)に desktop → source。
fn run_live_cases(
    gui: &mut RealOsGuiTest,
    environment: &Value,
    job_id: &al_core::JobId,
    dataset_fixture: &DatasetWorkspace,
    timeline_fixture: &mut ProductionTimeline,
    job_create_fixture: &mut JobCreateFixture,
    repo_sha: &Option<String>,
) -> Vec<ScenarioReport> {
    let windows = gui.windows();
    if windows.len() != 3 {
        return blocked_reports(
            repo_sha,
            &format!(
                "real-window session mounted {} windows, expected 3",
                windows.len()
            ),
            LANE_REAL,
            json!({
                "real_window_session": "closed",
                "windows": windows.len(),
            }),
        );
    }
    let desktop_window = windows[0];
    let source_window = windows[1];
    let dataset_window = windows[2];

    let mut reports = Vec::with_capacity(CASES.len());
    reports.push(desktop_jobs_case(
        gui,
        desktop_window,
        &spec_for(CASE_DESKTOP_JOBS, environment),
        job_id,
    ));
    reports.push(source_seek_case(
        gui,
        source_window,
        &spec_for(CASE_SOURCE_SEEK, environment),
        timeline_fixture,
    ));
    reports.push(dataset_workspace_case(
        gui,
        dataset_window,
        &spec_for(CASE_DATASET_WORKSPACE, environment),
        dataset_fixture,
    ));
    reports.push(preflight_case(gui, &spec_for(CASE_PREFLIGHT, environment)));

    // OS 入力 case の前提: source window を OS foreground にする。
    // 内部 activation ではなく GetForegroundWindow 観測を待つ。
    // 要求失敗時も続行し、`os_*` op が `NotRun`/`EnvironmentBlocked`
    // を正直に返すのに任せる(focus は case の被検査対象ではない)。
    let _ = gui.request_focus(source_window, true);
    let _ = settle_until(
        gui,
        |g| g.window_os_foreground(source_window).unwrap_or(false),
        120,
    );

    let mut input_safe = true;
    reports.push(pointer_seek_case(
        gui,
        source_window,
        &spec_for(CASE_POINTER_SEEK, environment),
        timeline_fixture,
        &mut input_safe,
    ));
    let _ = gui.request_focus(source_window, true);
    let _ = settle_until(
        gui,
        |g| g.window_os_foreground(source_window).unwrap_or(false),
        120,
    );
    reports.push(keyboard_seek_case(
        gui,
        source_window,
        &spec_for(CASE_KEYBOARD_SEEK, environment),
        timeline_fixture,
        &mut input_safe,
    ));

    // job-create form は desktop window 側にある。OS foreground を
    // desktop へ戻してから、pointer focus → keyboard entry → production
    // receipt/run → typed IME composition を同じ physical-input session
    // で直列に検証する。
    let _ = gui.request_focus(desktop_window, true);
    let _ = settle_until(
        gui,
        |g| g.window_os_foreground(desktop_window).unwrap_or(false),
        120,
    );
    reports.push(job_create_text_case(
        gui,
        desktop_window,
        &spec_for(CASE_JOB_CREATE_TEXT, environment),
        job_create_fixture,
        &mut input_safe,
    ));
    reports.push(job_create_ime_case(
        gui,
        desktop_window,
        &spec_for(CASE_JOB_CREATE_IME, environment),
        job_create_fixture,
        &mut input_safe,
    ));
    reports.push(capture_case(
        gui,
        desktop_window,
        DESKTOP_KEY,
        &spec_for(CASE_CAPTURE_DESKTOP, environment),
    ));
    reports.push(capture_case(
        gui,
        source_window,
        SEEK_KEY,
        &spec_for(CASE_CAPTURE_SOURCE, environment),
    ));
    // window を破棄する case は必ず最後 — 以降の case は window を
    // 前提にするため、catalog 順 = 実行順を維持する。
    reports.push(window_close_case(
        gui,
        desktop_window,
        &spec_for(CASE_WINDOW_CLOSE, environment),
    ));
    reports
}

fn spec_for(case: &LaneCase, environment: &Value) -> ScenarioSpec {
    ScenarioSpec::new(RunId::new(RUN_ID), ScenarioId::new(case.scenario))
        .case(CaseId::new(case.case))
        .required(required_capabilities(case))
        .environment(environment.clone())
        .timeout_ms(60_000)
}

// ---------------------------------------------------------------------
// fail-closed click input model
// ---------------------------------------------------------------------

/// Ordered physical operations of one click. The order is part of the
/// safety contract: down is never attempted before an aimed move, and up
/// is attempted exactly once after an injected down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClickStep {
    Move,
    Down,
    Up,
}

impl ClickStep {
    const fn op_name(self) -> &'static str {
        match self {
            Self::Move => "pointer-move",
            Self::Down => "mouse-down",
            Self::Up => "mouse-up",
        }
    }
}

#[derive(Debug, Clone)]
struct ClickOpRecord {
    step: ClickStep,
    result: Result<OsInputOutcome, String>,
}

/// Session-level release state. `Unconfirmed` is sticky in
/// `input_safe`: no later keyboard or pointer input may be injected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MouseRelease {
    NotPressed,
    Confirmed,
    Unconfirmed,
}

impl MouseRelease {
    const fn as_str(self) -> &'static str {
        match self {
            Self::NotPressed => "not_pressed",
            Self::Confirmed => "confirmed",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}

struct ClickEvidence {
    ops_json: Value,
    aim: Value,
}

enum ClickSeek {
    Complete(ClickEvidence),
    Incomplete {
        outcome: ScenarioOutcome,
        mouse_release: MouseRelease,
    },
}

struct RealClickContext<'a> {
    gui: &'a mut RealOsGuiTest,
    target: ScenarioTarget,
    seek: ComponentKey,
    frac: (f64, f64),
}

fn perform_click_step<C>(
    context: &mut C,
    step: ClickStep,
    perform: &mut impl FnMut(&mut C, ClickStep) -> Result<OsInputOutcome, ScenarioError>,
    ops: &mut Vec<ClickOpRecord>,
) -> Result<OsInputOutcome, ScenarioError> {
    let result = perform(context, step);
    ops.push(ClickOpRecord {
        step,
        result: match &result {
            Ok(outcome) => Ok(outcome.clone()),
            Err(error) => Err(error.to_string()),
        },
    });
    result
}

fn click_ops_json(ops: &[ClickOpRecord]) -> Value {
    let mut grouped = Map::new();
    for op in ops {
        let value = match &op.result {
            Ok(outcome) => op_json(outcome),
            Err(error) => json!({ "tag": "error", "detail": error }),
        };
        let name = op.step.op_name();
        match grouped.get_mut(name) {
            Some(Value::Array(values)) => values.push(value),
            Some(single) => {
                let first = std::mem::take(single);
                *single = json!([first, value]);
            }
            None => {
                grouped.insert(name.to_string(), value);
            }
        }
    }
    grouped.into()
}

/// absolute `SendInput` normalized-coordinate quantization and the
/// upstream real-window lane use a small physical-px tolerance. Exact
/// equality stays visible in evidence, but is not the attribution gate.
const OS_AIM_TOLERANCE_PX: i32 = 2;

fn aim_positions(outcome: &OsInputOutcome) -> Option<((i32, i32), (i32, i32))> {
    match outcome {
        OsInputOutcome::Injected {
            commanded: Some(commanded),
            cursor: Some(cursor),
            ..
        } => Some((*commanded, *cursor)),
        _ => None,
    }
}

fn aim_within_tolerance(positions: ((i32, i32), (i32, i32))) -> bool {
    let (commanded, cursor) = positions;
    (commanded.0 - cursor.0).abs() <= OS_AIM_TOLERANCE_PX
        && (commanded.1 - cursor.1).abs() <= OS_AIM_TOLERANCE_PX
}

fn aim_json(outcome: &OsInputOutcome) -> Value {
    match outcome {
        OsInputOutcome::Injected {
            commanded, cursor, ..
        } => {
            let positions = aim_positions(outcome);
            let exact = positions.is_some_and(|(commanded, cursor)| commanded == cursor);
            let within_tolerance = positions.is_some_and(aim_within_tolerance);
            json!({
                "commanded": commanded,
                "cursor": cursor,
                "delta_px": positions.map(|(commanded, cursor)| [
                    commanded.0 - cursor.0,
                    commanded.1 - cursor.1,
                ]),
                "tolerance_px": OS_AIM_TOLERANCE_PX,
                "exact_match": exact,
                "matched": within_tolerance,
            })
        }
        _ => Value::Null,
    }
}

fn aim_confirmed(outcome: &OsInputOutcome) -> bool {
    aim_positions(outcome).is_some_and(aim_within_tolerance)
}

fn insert_observed(result: &mut ScenarioOutcome, key: &str, value: Value) {
    if let Some(observed) = result.observed.as_mut().and_then(Value::as_object_mut) {
        observed.insert(key.to_string(), value);
    }
}

fn input_step_failure(ops_json: &Value, step: &str, error: &str) -> ScenarioOutcome {
    let mut result = ScenarioOutcome::new(ScenarioVerdict::Fail);
    result.detail = Some(format!("os input {step} failed: {error}"));
    result.observed = Some(json!({
        "ops": ops_json,
        "failed_step": step,
    }));
    result
}

fn click_step_failure(
    ops_json: &Value,
    step: ClickStep,
    error: &str,
    aim: Option<&Value>,
    mouse_release: MouseRelease,
) -> ScenarioOutcome {
    let mut result = input_step_failure(ops_json, step.op_name(), error);
    if let Some(aim) = aim {
        insert_observed(&mut result, "aim", aim.clone());
    }
    insert_observed(&mut result, "mouse_release", json!(mouse_release.as_str()));
    result
}

fn click_gate_outcome(
    ops_json: &Value,
    outcome: &OsInputOutcome,
    aim: Option<&Value>,
    mouse_release: MouseRelease,
) -> ScenarioOutcome {
    let mut result = gate_outcome(ops_json, outcome);
    if let Some(aim) = aim {
        insert_observed(&mut result, "aim", aim.clone());
    }
    insert_observed(&mut result, "mouse_release", json!(mouse_release.as_str()));
    result
}

fn foreground_failure(
    ops_json: &Value,
    phase: &str,
    error: &ScenarioError,
    aim: Option<&Value>,
) -> ScenarioOutcome {
    let mut result = ScenarioOutcome::new(ScenarioVerdict::Fail);
    result.detail = Some(format!(
        "os foreground observation failed before click input ({phase}): {error}"
    ));
    result.observed = Some(json!({
        "ops": ops_json,
        "foreground": { "phase": phase, "observation": "error" },
        "mouse_release": MouseRelease::NotPressed.as_str(),
    }));
    if let Some(aim) = aim {
        insert_observed(&mut result, "aim", aim.clone());
    }
    result
}

fn foreground_not_target(ops_json: &Value, phase: &str, aim: Option<&Value>) -> ScenarioOutcome {
    let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
    result.detail = Some(format!(
        "os input precondition unmet: target window is not the OS foreground ({phase})"
    ));
    result.observed = Some(json!({
        "ops": ops_json,
        "environment_blocked": true,
        "foreground": { "phase": phase, "target": false },
        "mouse_release": MouseRelease::NotPressed.as_str(),
    }));
    if let Some(aim) = aim {
        insert_observed(&mut result, "aim", aim.clone());
    }
    result
}

fn prior_release_unconfirmed_outcome() -> ScenarioOutcome {
    let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
    result.detail = Some(
        "prior_release_unconfirmed: input is stopped because a previous mouse release was not confirmed"
            .to_string(),
    );
    result.observed = Some(json!({
        "ops": {},
        "reason": "prior_release_unconfirmed",
        "mouse_release": MouseRelease::Unconfirmed.as_str(),
    }));
    result
}

fn release_unconfirmed_outcome(
    ops_json: &Value,
    outcome: &OsInputOutcome,
    aim: &Value,
) -> ScenarioOutcome {
    let op = op_json(outcome);
    let tag = op["tag"].as_str().unwrap_or("unknown");
    let detail = op["detail"].as_str().unwrap_or("no detail");
    let mut result = ScenarioOutcome::new(ScenarioVerdict::Fail);
    result.detail = Some(format!(
        "mouse release unconfirmed: mouse-up returned {tag} after injected mouse-down: {detail}"
    ));
    result.observed = Some(json!({
        "ops": ops_json,
        "aim": aim,
        "mouse_release": MouseRelease::Unconfirmed.as_str(),
    }));
    result
}

/// Executes one aimed click fail-closed. `perform` is the only input
/// injection path and is driven in ClickStep order; tests substitute a
/// mock to inspect that order. `foreground` is the RF-independent OS
/// foreground observation and is never retried implicitly.
fn click_seek<C>(
    input_safe: &mut bool,
    context: &mut C,
    mut foreground: impl FnMut(&mut C) -> Result<bool, ScenarioError>,
    mut perform: impl FnMut(&mut C, ClickStep) -> Result<OsInputOutcome, ScenarioError>,
) -> ClickSeek {
    if !*input_safe {
        return ClickSeek::Incomplete {
            outcome: prior_release_unconfirmed_outcome(),
            mouse_release: MouseRelease::Unconfirmed,
        };
    }

    let mut ops = Vec::new();
    match foreground(context) {
        Err(error) => {
            return ClickSeek::Incomplete {
                outcome: foreground_failure(&click_ops_json(&ops), "before_click", &error, None),
                mouse_release: MouseRelease::NotPressed,
            };
        }
        Ok(false) => {
            return ClickSeek::Incomplete {
                outcome: foreground_not_target(&click_ops_json(&ops), "before_click", None),
                mouse_release: MouseRelease::NotPressed,
            };
        }
        Ok(true) => {}
    }

    // Verify-and-retry aim, matching the upstream real-window lane.
    // Absolute normalized moves have quantization noise and external
    // pointer motion can race one read-back; persistent divergence stays
    // transport `NotRun`, never a product failure.
    const MAX_AIM_ATTEMPTS: usize = 3;
    #[cfg(test)]
    const AIM_RETRY_PAUSE: Duration = Duration::ZERO;
    #[cfg(not(test))]
    const AIM_RETRY_PAUSE: Duration = Duration::from_millis(200);
    let mut move_outcome = None;
    for attempt in 0..MAX_AIM_ATTEMPTS {
        let move_result = perform_click_step(context, ClickStep::Move, &mut perform, &mut ops);
        let outcome = match move_result {
            Err(error) => {
                return ClickSeek::Incomplete {
                    outcome: click_step_failure(
                        &click_ops_json(&ops),
                        ClickStep::Move,
                        &error.to_string(),
                        None,
                        MouseRelease::NotPressed,
                    ),
                    mouse_release: MouseRelease::NotPressed,
                };
            }
            Ok(outcome) => outcome,
        };
        if !matches!(outcome, OsInputOutcome::Injected { .. }) {
            return ClickSeek::Incomplete {
                outcome: click_gate_outcome(
                    &click_ops_json(&ops),
                    &outcome,
                    None,
                    MouseRelease::NotPressed,
                ),
                mouse_release: MouseRelease::NotPressed,
            };
        }
        let confirmed = aim_confirmed(&outcome);
        move_outcome = Some(outcome);
        if confirmed {
            break;
        }
        if attempt + 1 < MAX_AIM_ATTEMPTS {
            std::thread::sleep(AIM_RETRY_PAUSE);
        }
    }
    let move_outcome = move_outcome.expect("one aim attempt always runs");

    let aim = aim_json(&move_outcome);
    if !aim_confirmed(&move_outcome) {
        let mut outcome = ScenarioOutcome::new(ScenarioVerdict::NotRun);
        outcome.detail = Some(
            "aim not confirmed: pointer-move commanded/cursor diverged after retries".to_string(),
        );
        outcome.observed = Some(json!({
            "ops": click_ops_json(&ops),
            "aim": aim,
            "aim_attempts": ops.iter().filter(|op| op.step == ClickStep::Move).count(),
            "environment_blocked": true,
            "mouse_release": MouseRelease::NotPressed.as_str(),
        }));
        return ClickSeek::Incomplete {
            outcome,
            mouse_release: MouseRelease::NotPressed,
        };
    }

    let down_result = perform_click_step(context, ClickStep::Down, &mut perform, &mut ops);
    let down_outcome = match down_result {
        Err(error) => {
            *input_safe = false;
            return ClickSeek::Incomplete {
                outcome: click_step_failure(
                    &click_ops_json(&ops),
                    ClickStep::Down,
                    &error.to_string(),
                    Some(&aim),
                    MouseRelease::Unconfirmed,
                ),
                mouse_release: MouseRelease::Unconfirmed,
            };
        }
        Ok(outcome) => outcome,
    };
    if !matches!(down_outcome, OsInputOutcome::Injected { .. }) {
        return ClickSeek::Incomplete {
            outcome: click_gate_outcome(
                &click_ops_json(&ops),
                &down_outcome,
                Some(&aim),
                MouseRelease::NotPressed,
            ),
            mouse_release: MouseRelease::NotPressed,
        };
    }

    // A confirmed down is followed by exactly one up. The short hold is
    // part of the physical click itself: the app thread must be able to
    // consume the down before the up arrives, as in upstream's real OS
    // lane. No observation, oracle, or early return belongs between them.
    #[cfg(test)]
    const CLICK_HOLD: std::time::Duration = std::time::Duration::ZERO;
    #[cfg(not(test))]
    const CLICK_HOLD: std::time::Duration = std::time::Duration::from_millis(50);
    std::thread::sleep(CLICK_HOLD);
    let up_result = perform_click_step(context, ClickStep::Up, &mut perform, &mut ops);
    let up_outcome = match up_result {
        Err(error) => {
            *input_safe = false;
            return ClickSeek::Incomplete {
                outcome: click_step_failure(
                    &click_ops_json(&ops),
                    ClickStep::Up,
                    &error.to_string(),
                    Some(&aim),
                    MouseRelease::Unconfirmed,
                ),
                mouse_release: MouseRelease::Unconfirmed,
            };
        }
        Ok(outcome) => outcome,
    };
    if !matches!(up_outcome, OsInputOutcome::Injected { .. }) {
        *input_safe = false;
        return ClickSeek::Incomplete {
            outcome: release_unconfirmed_outcome(&click_ops_json(&ops), &up_outcome, &aim),
            mouse_release: MouseRelease::Unconfirmed,
        };
    }

    ClickSeek::Complete(ClickEvidence {
        ops_json: click_ops_json(&ops),
        aim,
    })
}

fn press_end_key<C>(
    context: &mut C,
    ops_json: &mut Value,
    aim: &Value,
    perform: impl FnOnce(&mut C) -> Result<OsInputOutcome, ScenarioError>,
) -> Result<OsInputOutcome, Box<ScenarioOutcome>> {
    let key_result = perform(context);
    let key_json = match &key_result {
        Ok(outcome) => op_json(outcome),
        Err(error) => json!({ "tag": "error", "detail": error.to_string() }),
    };
    ops_json
        .as_object_mut()
        .expect("ops object")
        .insert("key-end".to_string(), key_json);
    match key_result {
        Ok(outcome) if matches!(outcome, OsInputOutcome::Injected { .. }) => Ok(outcome),
        Ok(outcome) => {
            let mut gated = gate_outcome(ops_json, &outcome);
            insert_observed(&mut gated, "aim", aim.clone());
            insert_observed(
                &mut gated,
                "mouse_release",
                json!(MouseRelease::Confirmed.as_str()),
            );
            Err(Box::new(gated))
        }
        Err(error) => {
            let mut failed = input_step_failure(ops_json, "key-end", &error.to_string());
            insert_observed(&mut failed, "aim", aim.clone());
            insert_observed(
                &mut failed,
                "mouse_release",
                json!(MouseRelease::Confirmed.as_str()),
            );
            Err(Box::new(failed))
        }
    }
}

/// keyboard/IME 注入の前にも cursor contention gate を掛ける。click
/// 直後であっても物理ユーザーが操作を再開できるため、op ごとの安定
/// 観測を JSONL へ残し、不安定なら注入しない。
fn ensure_cursor_stability_for_key(
    ops_json: &mut Value,
    aim: &Value,
    op_name: &str,
) -> Result<(), Box<ScenarioOutcome>> {
    let stability = sample_cursor_stability();
    ops_json
        .as_object_mut()
        .expect("ops object")
        .insert(format!("cursor-stability-{op_name}"), stability.evidence());
    if stability.stable {
        return Ok(());
    }
    let mut outcome = cursor_unstable_outcome(&stability);
    insert_observed(&mut outcome, "ops", ops_json.clone());
    insert_observed(&mut outcome, "aim", aim.clone());
    insert_observed(
        &mut outcome,
        "mouse_release",
        json!(MouseRelease::Confirmed.as_str()),
    );
    Err(Box::new(outcome))
}

/// keyboard/IME は click 時点ではなく注入直前の foreground を再確認
/// する。物理ユーザーが alt-tab 等で foreground を奪った状態へ文字を
/// 流し込まず、focus 不成立を環境 blocked として fail-closed に残す。
fn ensure_real_key_preconditions(
    gui: &mut RealOsGuiTest,
    target: &ScenarioTarget,
    ops_json: &mut Value,
    aim: &Value,
    op_name: &str,
) -> Result<(), Box<ScenarioOutcome>> {
    ensure_cursor_stability_for_key(ops_json, aim, op_name)?;
    match gui.window_os_foreground(target.window) {
        Ok(true) => Ok(()),
        Ok(false) => {
            let mut outcome = foreground_not_target(ops_json, op_name, Some(aim));
            insert_observed(
                &mut outcome,
                "mouse_release",
                json!(MouseRelease::Confirmed.as_str()),
            );
            Err(Box::new(outcome))
        }
        Err(error) => {
            let mut outcome = foreground_failure(ops_json, op_name, &error, Some(aim));
            insert_observed(
                &mut outcome,
                "mouse_release",
                json!(MouseRelease::Confirmed.as_str()),
            );
            Err(Box::new(outcome))
        }
    }
}

/// 1 回の実 OS keyboard op を fail-closed に記録する。`Injected` は
/// acceptance であり delivery ではない — caller は `input_state` や
/// production receipt を oracle にする。`op_name` は JSONL の key。
fn perform_key_op<C>(
    context: &mut C,
    ops_json: &mut Value,
    aim: &Value,
    op_name: &'static str,
    perform: impl FnOnce(&mut C) -> Result<OsInputOutcome, ScenarioError>,
) -> Result<OsInputOutcome, Box<ScenarioOutcome>> {
    let key_result = perform(context);
    let key_json = match &key_result {
        Ok(outcome) => op_json(outcome),
        Err(error) => json!({ "tag": "error", "detail": error.to_string() }),
    };
    ops_json
        .as_object_mut()
        .expect("ops object")
        .insert(op_name.to_string(), key_json);
    match key_result {
        Ok(outcome) if matches!(outcome, OsInputOutcome::Injected { .. }) => Ok(outcome),
        Ok(outcome) => {
            let mut gated = gate_outcome(ops_json, &outcome);
            insert_observed(&mut gated, "aim", aim.clone());
            insert_observed(
                &mut gated,
                "mouse_release",
                json!(MouseRelease::Confirmed.as_str()),
            );
            Err(Box::new(gated))
        }
        Err(error) => {
            let mut failed = input_step_failure(ops_json, op_name, &error.to_string());
            insert_observed(&mut failed, "aim", aim.clone());
            insert_observed(
                &mut failed,
                "mouse_release",
                json!(MouseRelease::Confirmed.as_str()),
            );
            Err(Box::new(failed))
        }
    }
}

fn cleanup_insert(report: &mut ScenarioReport, key: &str, value: Value) {
    if report.cleanup.is_none() {
        report.cleanup = Some(json!({}));
    }
    if let Some(cleanup) = report.cleanup.as_mut().and_then(Value::as_object_mut) {
        cleanup.insert(key.to_string(), value);
    }
}

fn attach_mouse_release(report: &mut ScenarioReport, mouse_release: MouseRelease) {
    cleanup_insert(report, "mouse_release", json!(mouse_release.as_str()));
}

// ---------------------------------------------------------------------
// job-create real input helpers
// ---------------------------------------------------------------------

enum FieldEntry {
    Complete {
        evidence: Value,
        target: ScenarioTarget,
    },
    Stopped(ScenarioOutcome),
}

fn input_state_json(
    gui: &RealOsGuiTest,
    target: &ScenarioTarget,
    key: &ComponentKey,
) -> Result<Value, ScenarioError> {
    let state = gui.input_state(target, key)?;
    Ok(state.map_or(
        Value::Null,
        |(text, validation)| json!({ "text": text, "validation": validation }),
    ))
}

fn field_stop(mut outcome: ScenarioOutcome, key_name: &str, phase: &str) -> FieldEntry {
    insert_observed(&mut outcome, "job_create_field", json!(key_name));
    insert_observed(&mut outcome, "field_phase", json!(phase));
    FieldEntry::Stopped(outcome)
}

/// real pointer click で input へ focus を置き、real keyboard text と
/// Enter submit を 1 field 分実行する。text delivery が intended field
/// へ届かなかった場合は Enter を送らず Fail で止める(正しくない draft
/// を production service へ送らない)。
fn enter_job_create_field(
    gui: &mut RealOsGuiTest,
    fixture: &mut JobCreateFixture,
    window: WindowId,
    input_safe: &mut bool,
    key_name: &str,
    text: &str,
) -> Result<FieldEntry, ScenarioError> {
    let (target, key, evidence) = match click_component(gui, input_safe, window, key_name)? {
        ClickedComponent::Complete {
            target,
            key,
            evidence,
        } => (target, key, evidence),
        ClickedComponent::Incomplete { outcome, .. } => {
            return Ok(field_stop(outcome, key_name, "click"));
        }
    };
    let mut ops_json = evidence.ops_json;
    let aim = evidence.aim;
    let before = gui.input_state(&target, &key)?;
    let Some((before_text, before_validation)) = before else {
        let mut outcome = ScenarioOutcome::new(ScenarioVerdict::NotRun);
        outcome.detail = Some(format!(
            "job-create input {key_name} has no real editor state after a confirmed click; focus precondition is environment blocked"
        ));
        outcome.observed = Some(json!({
            "ops": ops_json,
            "aim": aim,
            "environment_blocked": true,
            "job_create_field": key_name,
            "field_phase": "before-state",
        }));
        outcome.targets = vec![target];
        return Ok(FieldEntry::Stopped(outcome));
    };

    if let Err(outcome) =
        ensure_real_key_preconditions(gui, &target, &mut ops_json, &aim, "type-text")
    {
        return Ok(field_stop(*outcome, key_name, "type-text"));
    }
    let type_target = target.clone();
    if let Err(outcome) = perform_key_op(gui, &mut ops_json, &aim, "type-text", move |gui| {
        gui.os_type_text(&type_target, text)
    }) {
        return Ok(field_stop(*outcome, key_name, "type-text"));
    }
    let expected_text = format!("{before_text}{text}");
    let wait_target = target.clone();
    let wait_key = key.clone();
    let wait_text = expected_text.clone();
    let delivery_budget = text_input_settle_budget(text);
    let typed_delivery_seen = settle_real_os_input_until(gui, delivery_budget, move |gui| {
        Ok(gui
            .input_state(&wait_target, &wait_key)?
            .is_some_and(|(after, _)| after == wait_text))
    })?;
    let after_type = gui.input_state(&target, &key)?;
    let typed_ok = typed_delivery_seen
        && after_type
            .as_ref()
            .is_some_and(|(after, _)| *after == expected_text);
    if !typed_ok {
        let mut outcome = ScenarioOutcome::new(ScenarioVerdict::Fail);
        outcome.detail = Some(
            "real keyboard text did not land in the intended job-create input; Enter was not sent"
                .to_string(),
        );
        outcome.observed = Some(json!({
            "ops": ops_json,
            "aim": aim,
            "job_create_field": key_name,
            "field_phase": "typed-delivery-oracle",
            "before": { "text": before_text, "validation": before_validation },
            "after_type": after_type.map(|(text, validation)| json!({
                "text": text,
                "validation": validation,
            })),
            "expected_text": expected_text,
            "delivery_wait": {
                "budget_ms": delivery_budget.as_millis(),
                "observed": typed_delivery_seen,
            },
        }));
        outcome.targets = vec![target];
        return Ok(FieldEntry::Stopped(outcome));
    }

    if let Err(outcome) =
        ensure_real_key_preconditions(gui, &target, &mut ops_json, &aim, "key-enter")
    {
        return Ok(field_stop(*outcome, key_name, "key-enter"));
    }
    let enter_target = target.clone();
    if let Err(outcome) = perform_key_op(gui, &mut ops_json, &aim, "key-enter", move |gui| {
        gui.os_press_key(&enter_target, OsKey::Enter)
    }) {
        return Ok(field_stop(*outcome, key_name, "key-enter"));
    }
    let minted = drain_real_os_input_intents(gui, REAL_KEY_INPUT_SETTLE)?;
    let intent_ok = minted.len() == 1
        && minted
            .first()
            .is_some_and(|minted| field_action_value(&minted.intent, &expected_text));
    let command_id = minted.first().map(|minted| minted.command_id.clone());
    let (events, reprojected) = route_job_create_intents(gui, fixture, window, &target, &minted)?;
    let receipt_applied = command_id
        .as_deref()
        .is_some_and(|id| applied_receipt(&events, id));
    let receipt_error = command_id
        .as_deref()
        .and_then(|id| error_receipt(&events, id));
    let after_submit = gui.input_state(&target, &key)?;

    let evidence = json!({
        "key": key_name,
        "typed_text": text,
        "focus_evidence": {
            "kind": "target-only-real-text-delivery-after-aimed-pointer-click",
            "aim": aim,
            "intended_key": key_name,
            "before_text": before_text,
            "after_type_text": after_type.as_ref().map(|(text, _)| text),
            "delivery_wait": {
                "budget_ms": delivery_budget.as_millis(),
                "observed": typed_delivery_seen,
            },
        },
        "ops": ops_json,
        "action_receipt_visible": {
            "action_intent_value_matches_delivery": intent_ok,
            "action_intent_count": minted.len(),
            "receipt_applied": receipt_applied,
            "receipt_error": receipt_error,
            "receipt_events": event_jsons(&events),
            "visible_input_after_submit": after_submit.map(|(text, validation)| json!({
                "text": text,
                "validation": validation,
            })),
            "reprojected": reprojected,
        },
    });
    Ok(FieldEntry::Complete { evidence, target })
}

// ---------------------------------------------------------------------
// cases
// ---------------------------------------------------------------------

/// `al.desktop.jobs`/`job-select-resume`: 共有 scenario を semantic
/// port で実行し、発行 intent 列が製品契約(select → tab → resume)
/// と一致するかを oracle とする。
fn desktop_jobs_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
    job_id: &al_core::JobId,
) -> ScenarioReport {
    run_scenario(gui, spec, |gui| {
        let outcome = desktop_jobs_scenario(&mut *gui, window)?;
        let actions = command_actions(&outcome.intents);
        let expected = vec![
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
        ];
        let ok = outcome.jobs_selected == Some(0) && actions == expected;
        let mut result = ScenarioOutcome::new(if ok {
            ScenarioVerdict::Pass
        } else {
            ScenarioVerdict::Fail
        });
        result.expected = Some(json!({ "actions": expected }));
        result.observed = Some(json!({
            "actions": actions,
            "jobs_selected": outcome.jobs_selected,
        }));
        result.targets = vec![outcome.target];
        if !ok {
            result.detail = Some(
                "desktop jobs intents diverged from the select→tab→resume contract".to_string(),
            );
        }
        Ok(result)
    })
}

/// `al.source.seek`/`seek-commit`: 共有 gesture/button scenario が
/// 発行した intent を production service/session へ routing し、
/// Commit applied receipt・navigation state・waveform/ruler/meter/
/// spectrogram payload・zoom clamp を oracle とする。
fn source_seek_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
    fixture: &mut ProductionTimeline,
) -> ScenarioReport {
    run_scenario(gui, spec, |gui| {
        match production_timeline_scenario(&mut *gui, fixture, window) {
            Ok((target, observed)) => {
                // semantic input は adapter port 経由だが、production session が
                // 得た最終 navigation は実 window にも返す。途中の再射影
                // payload は helper が commit/zoom ごとに検査済み。
                gui.update_view(window, fixture.visible_workspace_screen())?;
                gui.settle()?;
                let mut result = ScenarioOutcome::new(ScenarioVerdict::Pass);
                result.expected = Some(json!({
                    "commit_target": SEEK_TARGET,
                    "viewport_s_after_seek": [10.0, 20.0],
                    "zoom_widths_s": [5.0, 2.5, 10.0, 20.0, 30.0, 30.0, 10.0],
                    "final_zoom_reprojected": true,
                }));
                result.observed = Some(observed);
                result.targets = vec![target];
                Ok(result)
            }
            Err(error) => {
                let mut result = ScenarioOutcome::new(ScenarioVerdict::Fail);
                result.expected = Some(json!({
                    "commit_target": SEEK_TARGET,
                    "viewport_payload": "production reprojection matches navigation state",
                }));
                result.observed = Some(json!({ "oracle_error": error }));
                result.detail = Some(
                    "seek/zoom intents did not update the production viewport payload".to_string(),
                );
                Ok(result)
            }
        }
    })
}

/// `al.dataset.workspace`/`workspace-tabs`: Dataset tab→workspace
/// (Source/Spectrogram/Analysis)の tab 選択を共有 scenario で実行し、
/// `al.workspace`/`tab-select` intent 列・`selected` 観測・全 tab
/// component の mounted、および Analysis tab typed cell の AL 独立
/// oracle(`dataset_workspace_cells`)を合取して判定する。
fn dataset_workspace_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
    fixture: &DatasetWorkspace,
) -> ScenarioReport {
    run_scenario(gui, spec, |gui| {
        let outcome = dataset_workspace_scenario(&mut *gui, window)?;
        let actions = command_actions(&outcome.intents);
        let expected_actions = vec![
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
        ];
        let (cells_ok, cells) = dataset_workspace_cells(fixture);
        let selected_ok = outcome.selected == vec![Some(1), Some(2), Some(0)];
        let mounted_ok = outcome.mounted.iter().all(|(_, mounted)| *mounted);
        let ok = actions == expected_actions && selected_ok && mounted_ok && cells_ok;
        let mut result = ScenarioOutcome::new(if ok {
            ScenarioVerdict::Pass
        } else {
            ScenarioVerdict::Fail
        });
        result.expected = Some(json!({
            "actions": expected_actions,
            "selected": [1, 2, 0],
            "cells": cells,
        }));
        result.observed = Some(json!({
            "actions": actions,
            "selected": outcome.selected,
            "mounted": outcome
                .mounted
                .iter()
                .map(|(key, mounted)| json!({ "key": key, "mounted": mounted }))
                .collect::<Vec<_>>(),
        }));
        result.targets = vec![outcome.target];
        if !ok {
            result.detail = Some(
                "dataset workspace tabs/intents/cells diverged from the AL contract".to_string(),
            );
        }
        Ok(result)
    })
}

/// `al.real-os.input`/`os-input-preflight`: pointer+keyboard の
/// session preflight を実測し、`effective == false` は
/// `environment_blocked` の `NotRun`(GUI 不具合ではない)。
fn preflight_case(gui: &mut RealOsGuiTest, spec: &ScenarioSpec) -> ScenarioReport {
    run_scenario(gui, spec, |gui| {
        let report = gui.os_input_preflight(PreflightScope::PointerAndKeyboard);
        let checks: Vec<Value> = report
            .checks
            .iter()
            .map(|check| {
                json!({
                    "family": check.family,
                    "effective": check.effective,
                    "detail": check.detail,
                })
            })
            .collect();
        let mut result = ScenarioOutcome::new(if report.effective {
            ScenarioVerdict::Pass
        } else {
            ScenarioVerdict::NotRun
        });
        result.observed = Some(json!({
            "preflight": { "effective": report.effective, "checks": checks },
            "environment_blocked": !report.effective,
        }));
        if !report.effective {
            result.detail = Some(
                "os input preflight ineffective — environment blocked, not a GUI failure"
                    .to_string(),
            );
        }
        Ok(result)
    })
}

/// `al.real-os.pointer`/`seek-pointer-click`: 実 OS pointer で Seek
/// をクリックし、committed 値変化に加えて Commit intent が production
/// session の viewport payload を更新することを oracle とする。
/// click は move の aim 確認なしに down/up を送らず、down 成功後の
/// up 未確認を session 全体の入力停止として記録する。
fn pointer_seek_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
    fixture: &mut ProductionTimeline,
    input_safe: &mut bool,
) -> ScenarioReport {
    let mut click_release = None;
    let mut report = run_scenario(gui, spec, |gui| {
        let seek = ComponentKey::from(SEEK_KEY);
        let target =
            gui.resolve_target(&TargetQuery::new(window, al_view()).component(seek.clone()))?;
        let before = gui.observe(&target, &seek)?.committed.map(|v| v.plain);

        let click = click_component_frac(gui, input_safe, window, SEEK_KEY, (0.75, 0.5))?;
        let (ops_json, aim) = match click {
            ClickedComponent::Complete { evidence, .. } => (evidence.ops_json, evidence.aim),
            ClickedComponent::Incomplete {
                outcome,
                mouse_release,
            } => {
                click_release = Some(mouse_release);
                return Ok(outcome);
            }
        };
        click_release = Some(MouseRelease::Confirmed);

        let intents = drain_real_os_input_intents(gui, REAL_CLICK_INPUT_SETTLE)?;
        let after = gui.observe(&target, &seek)?;
        let production = route_seek_intents_with_receipts(gui, fixture, &target, window, &intents);
        let (production_ok, production_evidence, production_update) = match production {
            Ok(routed) => (true, routed.evidence, routed.update),
            Err(error) => (false, json!({ "oracle_error": error }), None),
        };
        if production_update.is_some() {
            // composition root と同じく、applied receipt に伴う再射影を
            // 同じ window へ返す。payload oracle は production desktop spec
            // を検査済みで、visible source window には同じ navigation の
            // workspace 形を適用する。`update_view` は generation を進めず、
            // 後続の OS input target を stale にしない。
            gui.update_view(window, fixture.visible_workspace_screen())?;
            gui.settle()?;
        }
        let after_plain = after.committed.map(|v| v.plain);
        let moved = after_plain.is_some_and(|p| before.is_none_or(|b| (p - b).abs() > 1e-9));
        let ok = moved && production_ok;
        let mut result = ScenarioOutcome::new(if ok {
            ScenarioVerdict::Pass
        } else {
            ScenarioVerdict::Fail
        });
        result.expected = Some(json!({
            "commit_target": SEEK_TARGET,
            "pointer": "click at 75% of seek bounds",
            "production_viewport_payload": true,
        }));
        result.observed = Some(json!({
            "ops": ops_json,
            "aim": aim,
            "mouse_release": MouseRelease::Confirmed.as_str(),
            "before_plain": before,
            "after": after.committed.map(|v| json!({"plain": v.plain, "normalized": v.normalized})),
            "production": production_evidence,
        }));
        result.targets = vec![target];
        if !ok {
            result.detail =
                Some("real pointer click did not update the production seek viewport".to_string());
        }
        Ok(result)
    });
    if let Some(mouse_release) = click_release {
        attach_mouse_release(&mut report, mouse_release);
    }
    report
}

/// `al.real-os.keyboard`/`seek-key-end`: 実 OS pointer click で Seek
/// に focus を置いた後、実 OS keyboard `End` で最大値へ Set し、
/// committed normalized ≈ 1.0 と production viewport 更新を oracle
/// とする。focus click とその production oracle が成立した後だけ
/// `End` を一度送り、click/key の未注入や部分送信で先へ進まない。
fn keyboard_seek_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
    fixture: &mut ProductionTimeline,
    input_safe: &mut bool,
) -> ScenarioReport {
    let mut click_release = None;
    let mut report = run_scenario(gui, spec, |gui| {
        let seek = ComponentKey::from(SEEK_KEY);
        let target =
            gui.resolve_target(&TargetQuery::new(window, al_view()).component(seek.clone()))?;

        // component focus は実 click でのみ得られる(GPUI の
        // pointer→focus 経路)。click 自体も証拠として記録する。
        let click = click_component_frac(gui, input_safe, window, SEEK_KEY, (0.5, 0.5))?;
        let (mut ops_json, aim) = match click {
            ClickedComponent::Complete { evidence, .. } => (evidence.ops_json, evidence.aim),
            ClickedComponent::Incomplete {
                outcome,
                mouse_release,
            } => {
                click_release = Some(mouse_release);
                return Ok(outcome);
            }
        };
        click_release = Some(MouseRelease::Confirmed);

        let focus_intents = drain_real_os_input_intents(gui, REAL_CLICK_INPUT_SETTLE)?;
        let focus_production =
            route_seek_intents_with_receipts(gui, fixture, &target, window, &focus_intents);
        let focus_evidence = match focus_production {
            Ok(routed) => {
                if routed.update.is_some() {
                    gui.update_view(window, fixture.visible_workspace_screen())?;
                    gui.settle()?;
                }
                routed.evidence
            }
            Err(error) => {
                let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
                result.observed = Some(json!({
                    "ops": ops_json,
                    "aim": aim,
                    "environment_blocked": true,
                    "mouse_release": MouseRelease::Confirmed.as_str(),
                    "focus_production": { "oracle_error": error },
                }));
                result.detail = Some(
                    "real focus click did not reach the production seek session; focus precondition is environment blocked"
                        .to_string(),
                );
                result.targets = vec![target];
                return Ok(result);
            }
        };

        if let Err(outcome) =
            ensure_real_key_preconditions(gui, &target, &mut ops_json, &aim, "key-end")
        {
            return Ok(*outcome);
        }
        let key_target = target.clone();
        if let Err(outcome) = press_end_key(gui, &mut ops_json, &aim, move |gui| {
            gui.os_press_key(&key_target, OsKey::End)
        }) {
            return Ok(*outcome);
        }

        let intents = drain_real_os_input_intents(gui, REAL_KEY_INPUT_SETTLE)?;
        let after = gui.observe(&target, &seek)?;
        let production = route_seek_intents_with_receipts(gui, fixture, &target, window, &intents);
        let (production_ok, production_evidence, production_update) = match production {
            Ok(routed) => (true, routed.evidence, routed.update),
            Err(error) => (false, json!({ "oracle_error": error }), None),
        };
        if production_update.is_some() {
            gui.update_view(window, fixture.visible_workspace_screen())?;
            gui.settle()?;
        }
        let normalized = after.committed.map(|v| v.normalized);
        let ok = normalized.is_some_and(|n| n > 0.99) && production_ok;
        let mut result = ScenarioOutcome::new(if ok {
            ScenarioVerdict::Pass
        } else {
            ScenarioVerdict::Fail
        });
        result.expected = Some(json!({
            "key": "End",
            "committed_normalized_min": 0.99,
            "production_viewport_payload": true,
        }));
        result.observed = Some(json!({
            "ops": ops_json,
            "aim": aim,
            "mouse_release": MouseRelease::Confirmed.as_str(),
            "committed": after.committed.map(|v| json!({"plain": v.plain, "normalized": v.normalized})),
            "focus_production": focus_evidence,
            "key_production": production_evidence,
        }));
        result.targets = vec![target];
        if !ok {
            result.detail = Some(
                "real End key did not move the production seek viewport to its maximum".to_string(),
            );
        }
        Ok(result)
    });
    if let Some(mouse_release) = click_release {
        attach_mouse_release(&mut report, mouse_release);
    }
    report
}

/// `al.real-os.job_create`/`text-entry-run`: 実 pointer click で
/// job-create field へ focus を置き、実 keyboard ASCII text を role/path/
/// stages へ入れ、実 click の Run intent を production `DesktopSession`/
/// `AlGuiService` へ route する。type-text の OS acceptance は証拠にせず、
/// intended field の text・binding intent・applied receipt・terminal
/// receipt・persisted manifest を oracle にする。
fn job_create_text_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
    fixture: &mut JobCreateFixture,
    input_safe: &mut bool,
) -> ScenarioReport {
    let mut click_release = None;
    let mut report = run_scenario(gui, spec, |gui| {
        let setup = show_job_create_tab(gui, fixture, window)?;
        let path_key = command::job_create_input_key(0, "path");
        let role_key = command::job_create_input_key(0, "role");
        let path_text = fixture.wav.display().to_string();
        let mut fields = Map::new();
        let mut field_targets = BTreeMap::new();
        let mut targets = Vec::new();

        for (name, key, text) in [
            ("path", path_key.as_str(), path_text.as_str()),
            ("role", role_key.as_str(), "capture_bug"),
            ("stages", command::JOB_CREATE_STAGES_KEY, "ingest"),
        ] {
            match enter_job_create_field(gui, fixture, window, input_safe, key, text)? {
                FieldEntry::Complete { evidence, target } => {
                    fields.insert(name.to_string(), evidence);
                    field_targets.insert(name.to_string(), target.clone());
                    targets.push(target);
                }
                FieldEntry::Stopped(mut outcome) => {
                    insert_observed(
                        &mut outcome,
                        "completed_fields",
                        Value::Object(fields.clone()),
                    );
                    insert_observed(&mut outcome, "tab_setup", setup);
                    return Ok(outcome);
                }
            }
        }

        let field_oracle = |name: &str| {
            fields.get(name).is_some_and(|field| {
                field["action_receipt_visible"]["action_intent_value_matches_delivery"].as_bool()
                    == Some(true)
                    && field["action_receipt_visible"]["receipt_applied"].as_bool() == Some(true)
            })
        };
        let path_ok = field_oracle("path");
        let role_ok = field_oracle("role");
        let stages_ok = field_oracle("stages");

        let (run_target, _run_key, run_click) =
            match click_component(gui, input_safe, window, command::JOB_CREATE_RUN_KEY)? {
                ClickedComponent::Complete {
                    target,
                    key,
                    evidence,
                } => (target, key, evidence),
                ClickedComponent::Incomplete {
                    outcome,
                    mouse_release,
                } => {
                    click_release = Some(mouse_release);
                    let mut outcome = outcome;
                    insert_observed(
                        &mut outcome,
                        "completed_fields",
                        Value::Object(fields.clone()),
                    );
                    insert_observed(&mut outcome, "tab_setup", setup);
                    return Ok(outcome);
                }
            };
        click_release = Some(MouseRelease::Confirmed);
        targets.push(run_target.clone());
        let run_ops = run_click.ops_json;
        let run_aim = run_click.aim;

        let minted = drain_real_os_input_intents(gui, REAL_CLICK_INPUT_SETTLE)?;
        let run_action_correct = minted.len() == 1
            && minted.first().is_some_and(|minted| {
                action_is(
                    &minted.intent,
                    command::JOB_CREATE_TARGET,
                    command::ACTION_JOB_CREATE_RUN,
                )
            });
        let run_command_id = minted.first().map(|minted| minted.command_id.clone());
        let (events, mut run_reprojected) =
            route_job_create_intents(gui, fixture, window, &run_target, &minted)?;
        let mut all_events = events;
        let ack_ticket = all_events.iter().find_map(|event| match event {
            Event::Result {
                ok: true,
                data: Some(data),
                ..
            } if data.get("status").is_none() => data.get("job").and_then(Value::as_u64),
            _ => None,
        });

        let started = std::time::Instant::now();
        let mut pump_count = 0usize;
        while ack_ticket.is_some() && started.elapsed() < std::time::Duration::from_secs(15) {
            if run_command_id.as_deref().is_some_and(|id| {
                terminal_receipt(&all_events, id).is_some() && finished_job(&all_events).is_some()
            }) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            let (events, reprojected) = pump_job_create_jobs(gui, fixture, window, &run_target)?;
            pump_count += 1;
            run_reprojected |= reprojected;
            all_events.extend(events);
            if !fixture.has_running_jobs()
                && pump_count > 0
                && run_command_id
                    .as_deref()
                    .and_then(|id| terminal_receipt(&all_events, id))
                    .is_none()
            {
                break;
            }
        }

        let finished = finished_job(&all_events);
        let terminal_ticket = run_command_id
            .as_deref()
            .and_then(|id| terminal_receipt(&all_events, id));
        let receipt_pair_ok = match (&finished, terminal_ticket) {
            (Some((finished_ticket, _)), Some(terminal)) => finished_ticket == &terminal,
            _ => false,
        };
        let adopted = finished.as_ref().is_some_and(|(_, raw_job_id)| {
            JobId::parse(raw_job_id)
                .ok()
                .is_some_and(|job| fixture.session.selected_job() == Some(&job))
        });

        let mut manifest_ok = false;
        let mut manifest_evidence = Value::Null;
        if let Some((_, raw_job_id)) = &finished
            && let Ok(job) = JobId::parse(raw_job_id)
        {
            match JobService::new(&fixture.base).inspect(&job) {
                Ok(inspection) => {
                    let expected_path =
                        std::path::absolute(&fixture.wav).unwrap_or_else(|_| fixture.wav.clone());
                    let input = inspection.manifest.inputs.first();
                    let input_ok = input.is_some_and(|input| {
                        input.role == InputRole::CaptureBug && input.path == expected_path
                    });
                    let stage_rows = inspection
                        .manifest
                        .stages
                        .iter()
                        .map(|stage| {
                            json!({
                                "stage": stage.stage,
                                "status": stage.status,
                            })
                        })
                        .collect::<Vec<_>>();
                    let stages_manifest_ok = inspection.manifest.stages.len() == 1
                        && inspection.manifest.stages[0].stage == StageKind::Ingest
                        && inspection.manifest.stages[0].status == StageStatus::Completed;
                    manifest_ok = input_ok && stages_manifest_ok;
                    manifest_evidence = json!({
                        "job_id": raw_job_id,
                        "input_role": input.map(|input| input.role),
                        "input_path": input.map(|input| input.path.display().to_string()),
                        "expected_input_role": InputRole::CaptureBug,
                        "expected_input_path": expected_path.display().to_string(),
                        "input_ok": input_ok,
                        "stages": stage_rows,
                        "stages_ok": stages_manifest_ok,
                    });
                }
                Err(error) => {
                    manifest_evidence = json!({ "inspect_error": error.to_string() });
                }
            }
        }

        let path_component = ComponentKey::from(path_key.as_str());
        let role_component = ComponentKey::from(role_key.as_str());
        let stages_component = ComponentKey::from(command::JOB_CREATE_STAGES_KEY);
        let visible_after_run = json!({
            "path": input_state_json(
                gui,
                field_targets.get("path").expect("completed path target"),
                &path_component,
            )?,
            "role": input_state_json(
                gui,
                field_targets.get("role").expect("completed role target"),
                &role_component,
            )?,
            "stages": input_state_json(
                gui,
                field_targets.get("stages").expect("completed stages target"),
                &stages_component,
            )?,
        });

        let ok = path_ok
            && role_ok
            && stages_ok
            && run_action_correct
            && ack_ticket.is_some()
            && receipt_pair_ok
            && adopted
            && manifest_ok;
        let mut result = ScenarioOutcome::new(if ok {
            ScenarioVerdict::Pass
        } else {
            ScenarioVerdict::Fail
        });
        result.expected = Some(json!({
            "focus": "real pointer click into path/role/stages inputs and Run button",
            "ascii_text": {
                "role": "capture_bug",
                "path": path_text,
                "stages": "ingest",
            },
            "receipts": "set-field applied, run ack + finished job event + terminal applied receipt",
            "manifest": {
                "input_role": "capture_bug",
                "input_path": path_text,
                "stages": [{ "stage": "ingest", "status": "completed" }],
            },
        }));
        result.observed = Some(json!({
            "tab_setup": setup,
            "fields": Value::Object(fields),
            "run": {
                "ops": run_ops,
                "aim": run_aim,
                "mouse_release": MouseRelease::Confirmed.as_str(),
                "action_intent_correct": run_action_correct,
                "action_intent_count": minted.len(),
                "ack_ticket": ack_ticket,
                "finished_job": finished,
                "terminal_ticket": terminal_ticket,
                "receipt_pair_ok": receipt_pair_ok,
                "adopted_by_desktop_session": adopted,
                "reprojected": run_reprojected,
                "events": event_jsons(&all_events),
                "production_validation": fixture.session.job_create_projection().validation,
            },
            "manifest": manifest_evidence,
            "visible_after_run": visible_after_run,
        }));
        result.targets = targets;
        if !ok {
            result.detail = Some(
                "real job-create text entry/run did not reach the production draft, receipt, or persisted manifest"
                    .to_string(),
            );
        }
        Ok(result)
    });
    if let Some(mouse_release) = click_release {
        attach_mouse_release(&mut report, mouse_release);
    }
    report
}

fn ime_outcome_json(outcome: &OsImeOutcome) -> Value {
    match outcome {
        OsImeOutcome::Injected { action, detail } => json!({
            "tag": "injected",
            "action": action,
            "detail": detail,
        }),
        OsImeOutcome::Unsupported { reason } => json!({
            "tag": "unsupported",
            "detail": reason,
        }),
        OsImeOutcome::EnvironmentBlocked { detail } => json!({
            "tag": "environment_blocked",
            "detail": detail,
        }),
        OsImeOutcome::NotRun { reason } => json!({
            "tag": "not_run",
            "detail": reason,
        }),
        _ => json!({ "tag": "unknown" }),
    }
}

fn ime_delivery_json(delivery: &ImeDelivery) -> Value {
    json!({
        "observed": delivery.observed,
        "start_composition": delivery.start_composition,
        "result_composition": delivery.result_composition,
        "end_composition": delivery.end_composition,
        "committed_chars": delivery.committed_chars,
        "committed_text": delivery.committed_text,
        "result_text": delivery.result_text,
        "composition_text": delivery.composition_text,
        "commit_confirmed": delivery.commit_confirmed(),
        "messages": delivery.messages.iter().map(|message| json!({
            "message": message.message,
            "wparam": message.wparam,
            "lparam": message.lparam,
            "text": message.text,
            "comp_str": message.comp_str,
            "result_str": message.result_str,
        })).collect::<Vec<_>>(),
    })
}

fn ime_gate_outcome(ops: &Value, outcome: &OsImeOutcome) -> ScenarioOutcome {
    let mut result = match outcome {
        OsImeOutcome::Unsupported { reason } => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::Unsupported);
            result.detail = Some(format!("os ime unsupported: {reason}"));
            result
        }
        OsImeOutcome::EnvironmentBlocked { detail } => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            result.detail = Some(format!("os ime environment blocked: {detail}"));
            result
        }
        OsImeOutcome::NotRun { reason } => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            result.detail = Some(format!("os ime precondition unmet: {reason}"));
            result
        }
        _ => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            result.detail = Some("unrecognized OsImeOutcome variant".to_string());
            result
        }
    };
    let blocked = matches!(outcome, OsImeOutcome::EnvironmentBlocked { .. });
    result.observed = Some(json!({
        "ops": ops,
        "environment_blocked": blocked,
        "ime_outcome": ime_outcome_json(outcome),
    }));
    result
}

/// `al.real-os.job_create`/`ime-typed-composition`: ruviform
/// `eed97aae` の typed IME drive を consumer の job-create input へ
/// 結び付ける。composition 中文字列は WndProc tap の `GCS_COMPSTR`、
/// commit 後文字列は `GCS_RESULTSTR`/delivered chars、consumer visible
/// state は `input_state`、service 側到達は invalid input_id の reject
/// receipt で区別して記録する。programmatic `ImmSetCompositionString`
/// の成功や semantic text entry は使わない。
fn job_create_ime_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
    fixture: &mut JobCreateFixture,
    input_safe: &mut bool,
) -> ScenarioReport {
    let mut click_release = None;
    let mut report = run_scenario(gui, spec, |gui| {
        let setup = show_job_create_tab(gui, fixture, window)?;
        let key_name = command::job_create_input_key(0, "input_id");
        let (target, key, click) = match click_component(gui, input_safe, window, &key_name)? {
            ClickedComponent::Complete {
                target,
                key,
                evidence,
            } => (target, key, evidence),
            ClickedComponent::Incomplete {
                outcome,
                mouse_release,
            } => {
                click_release = Some(mouse_release);
                let mut outcome = outcome;
                insert_observed(&mut outcome, "tab_setup", setup);
                return Ok(outcome);
            }
        };
        click_release = Some(MouseRelease::Confirmed);
        let mut ops_json = click.ops_json;
        let aim = click.aim;
        let before = gui.input_state(&target, &key)?;
        let before_text = before
            .as_ref()
            .map(|(text, _)| text.clone())
            .unwrap_or_default();

        if let Err(outcome) = ensure_real_key_preconditions(
            gui,
            &target,
            &mut ops_json,
            &aim,
            "ime-typed-composition",
        ) {
            let mut outcome = *outcome;
            insert_observed(&mut outcome, "tab_setup", setup);
            insert_observed(&mut outcome, "job_create_field", json!(key_name));
            outcome.targets = vec![target];
            return Ok(outcome);
        }
        let (ime_outcome, delivery) = gui.os_type_composition(&target, "ka")?;
        ops_json.as_object_mut().expect("ops object").insert(
            "ime-typed-composition".to_string(),
            ime_outcome_json(&ime_outcome),
        );
        if !matches!(ime_outcome, OsImeOutcome::Injected { .. }) {
            let mut outcome = ime_gate_outcome(&ops_json, &ime_outcome);
            insert_observed(&mut outcome, "aim", aim);
            insert_observed(&mut outcome, "tab_setup", setup);
            insert_observed(&mut outcome, "job_create_field", json!(key_name));
            outcome.targets = vec![target];
            return Ok(outcome);
        }
        settle_real_os_input(gui, REAL_KEY_INPUT_SETTLE)?;

        if !delivery.observed {
            let mut outcome = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            outcome.detail = Some(
                "typed IME drive was accepted but the WndProc delivery oracle did not run"
                    .to_string(),
            );
            outcome.observed = Some(json!({
                "ops": ops_json,
                "aim": aim,
                "tab_setup": setup,
                "job_create_field": key_name,
                "ime_delivery": ime_delivery_json(&delivery),
            }));
            outcome.targets = vec![target];
            return Ok(outcome);
        }

        let committed_text = delivery
            .result_text
            .clone()
            .or_else(|| delivery.committed_text.clone())
            .unwrap_or_default();
        let after_composition = gui.input_state(&target, &key)?;
        let after_text = after_composition
            .as_ref()
            .map(|(text, _)| text.clone())
            .unwrap_or_default();
        let expected_after = format!("{before_text}{committed_text}");
        let composition_in_progress = delivery
            .composition_text
            .as_deref()
            .is_some_and(|text| !text.is_empty());
        let post_commit = !committed_text.is_empty();
        let visible_matches_commit = !committed_text.is_empty() && after_text == expected_after;
        let delivery_ok = delivery.commit_confirmed()
            && composition_in_progress
            && post_commit
            && visible_matches_commit;
        if !delivery_ok {
            let mut outcome = ScenarioOutcome::new(ScenarioVerdict::Fail);
            outcome.detail = Some(
                "typed IME composition/commit delivery did not reach the intended job-create input"
                    .to_string(),
            );
            outcome.expected = Some(json!({
                "composition_text": "non-empty GCS_COMPSTR",
                "committed_text": "non-empty GCS_RESULTSTR or delivered chars",
                "visible_input_matches_commit": true,
            }));
            outcome.observed = Some(json!({
                "ops": ops_json,
                "aim": aim,
                "tab_setup": setup,
                "job_create_field": key_name,
                "before_text": before_text,
                "after_composition": after_composition,
                "expected_after": expected_after,
                "composition_in_progress_observed": composition_in_progress,
                "post_commit_observed": post_commit,
                "visible_matches_commit": visible_matches_commit,
                "ime_delivery": ime_delivery_json(&delivery),
            }));
            outcome.targets = vec![target];
            return Ok(outcome);
        }

        if let Err(outcome) =
            ensure_real_key_preconditions(gui, &target, &mut ops_json, &aim, "key-enter-submit")
        {
            let mut outcome = *outcome;
            insert_observed(&mut outcome, "tab_setup", setup);
            insert_observed(&mut outcome, "job_create_field", json!(key_name));
            insert_observed(&mut outcome, "ime_delivery", ime_delivery_json(&delivery));
            outcome.targets = vec![target];
            return Ok(outcome);
        }
        let enter_target = target.clone();
        if let Err(outcome) =
            perform_key_op(gui, &mut ops_json, &aim, "key-enter-submit", move |gui| {
                gui.os_press_key(&enter_target, OsKey::Enter)
            })
        {
            let mut outcome = *outcome;
            insert_observed(&mut outcome, "tab_setup", setup);
            insert_observed(&mut outcome, "job_create_field", json!(key_name));
            insert_observed(&mut outcome, "ime_delivery", ime_delivery_json(&delivery));
            return Ok(outcome);
        }
        let minted = drain_real_os_input_intents(gui, REAL_KEY_INPUT_SETTLE)?;
        let committed_intent_count = minted
            .iter()
            .filter(|minted| field_action_value(&minted.intent, &expected_after))
            .count();
        let (events, reprojected) =
            route_job_create_intents(gui, fixture, window, &target, &minted)?;
        let receipt_errors = minted
            .iter()
            .filter_map(|minted| error_receipt(&events, &minted.command_id))
            .collect::<Vec<_>>();
        let projection_validation = fixture.session.job_create_projection().validation.clone();
        let receipt_reflects_commit = !receipt_errors.is_empty();

        let ok = composition_in_progress
            && post_commit
            && visible_matches_commit
            && committed_intent_count > 0
            && receipt_reflects_commit
            && !projection_validation.is_empty();
        let mut result = ScenarioOutcome::new(if ok {
            ScenarioVerdict::Pass
        } else {
            ScenarioVerdict::Fail
        });
        result.expected = Some(json!({
            "composition_text": "non-empty in-progress string from real typed IME composition",
            "committed_text": "non-empty post-commit string visible in the intended input",
            "service_receipt": "committed input_id reaches the production service and is rejected by validation",
        }));
        result.observed = Some(json!({
            "tab_setup": setup,
            "job_create_field": key_name,
            "focus_evidence": {
                "kind": "target-only-ime-delivery-after-aimed-pointer-click",
                "aim": aim,
                "intended_key": key_name,
                "before_text": before_text,
                "after_composition_text": after_text,
            },
            "ops": ops_json,
            "ime_outcome": ime_outcome_json(&ime_outcome),
            "ime_delivery": ime_delivery_json(&delivery),
            "composition_in_progress_observed": composition_in_progress,
            "post_commit_observed": post_commit,
            "visible_matches_commit": visible_matches_commit,
            "action_receipt_visible": {
                "committed_action_intent_count": committed_intent_count,
                "action_intent_count": minted.len(),
                "receipt_errors": receipt_errors,
                "receipt_events": event_jsons(&events),
                "projection_validation": projection_validation,
                "reprojected": reprojected,
                "visible_input_after_submit": after_composition,
            },
        }));
        result.targets = vec![target];
        if !ok {
            result.detail = Some(
                "typed IME composition did not produce both composition-phase and committed consumer evidence"
                    .to_string(),
            );
        }
        Ok(result)
    });
    if let Some(mouse_release) = click_release {
        attach_mouse_release(&mut report, mouse_release);
    }
    report
}

/// `al.real-os.visual`/`capture-frame-*`: `VisualGuiTest::capture_frame`
/// の実 OS pixel capture。`Captured` は `last_capture_meta` の
/// backend/寸法/scale を証拠に記録し、`Unsupported`/`NotRun` は
/// そのまま verdict へ写す(backend 不在を Fail にしない)。
fn capture_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    component: &str,
    spec: &ScenarioSpec,
) -> ScenarioReport {
    run_scenario(gui, spec, |gui| {
        let key = ComponentKey::from(component);
        let target = gui.resolve_target(&TargetQuery::new(window, al_view()).component(key))?;
        match gui.capture_frame(&target)? {
            CaptureOutcome::Captured(image) => {
                let meta = gui.last_capture_meta();
                let pixels_ok = image.pixel_count() > 0;
                let mut result = ScenarioOutcome::new(if pixels_ok {
                    ScenarioVerdict::Pass
                } else {
                    ScenarioVerdict::Fail
                });
                result.observed = Some(json!({
                    "capture": {
                        "backend": meta.map(|m| m.backend),
                        "width": meta.map(|m| m.width),
                        "height": meta.map(|m| m.height),
                        "scale_factor": meta.map(|m| m.scale_factor),
                        "pixel_count": image.pixel_count(),
                    },
                }));
                result.targets = vec![target];
                if !pixels_ok {
                    result.detail = Some("captured frame carried no pixels".to_string());
                }
                Ok(result)
            }
            CaptureOutcome::Unsupported { reason } => {
                let mut result = ScenarioOutcome::new(ScenarioVerdict::Unsupported);
                result.observed = Some(json!({"capture": "unsupported", "reason": reason}));
                result.detail = Some(format!("pixel capture unsupported: {reason}"));
                result.targets = vec![target];
                Ok(result)
            }
            CaptureOutcome::NotRun { reason } => {
                let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
                result.observed = Some(json!({"capture": "not_run", "reason": reason}));
                result.detail = Some(format!("pixel capture not run: {reason}"));
                result.targets = vec![target];
                Ok(result)
            }
            _ => {
                let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
                result.detail = Some("unrecognized CaptureOutcome variant".to_string());
                result.targets = vec![target];
                Ok(result)
            }
        }
    })
}

/// `al.real-os.window`/`close-veto-approve`: window close/DPI 観測面
/// (`ruviform#709`、pin `b6d0cc6a`)の consumer 側検証。
/// `window_geometry` の実測値(scale factor・physical 寸法)を記録し、
/// `request_close` + armed `Veto` で window が生存し、続く armed
/// `Approve` で `Destroyed` へ至ることを `window_events` で oracle
/// 判定する。観測面の前提が無い(`window_geometry`/`request_close`
/// の `ScenarioError`)やイベントが settle 予算内に観測できない
/// 場合は `NotRun` — 観測不能を Pass にしない。catalog 最後の
/// case で、desktop window を実際に閉じる。
fn window_close_case(
    gui: &mut RealOsGuiTest,
    window: WindowId,
    spec: &ScenarioSpec,
) -> ScenarioReport {
    run_scenario(gui, spec, |gui| {
        let not_run = |reason: String| {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            result.detail = Some(reason);
            result.observed = Some(json!({ "observed": "environment_blocked" }));
            result
        };

        let geometry = match gui.window_geometry(window) {
            Ok(geometry) => json!({
                "origin_x": geometry.origin_x,
                "origin_y": geometry.origin_y,
                "width": geometry.width,
                "height": geometry.height,
                "scale_factor": geometry.scale_factor,
            }),
            Err(error) => {
                return Ok(not_run(format!("window_geometry unavailable: {error}")));
            }
        };

        // Phase 1: armed Veto — close request は拒否され window は生存。
        gui.arm_close_response(window, CloseDecision::Veto);
        if let Err(error) = gui.request_close(window) {
            return Ok(not_run(format!("request_close unavailable: {error}")));
        }
        let close_seen = settle_until(
            gui,
            |g| {
                g.window_events(window)
                    .contains(&WindowLifecycleEvent::CloseRequested)
            },
            50,
        )?;
        let after_veto_events = gui.window_events(window);
        let alive_after_veto = gui.windows().contains(&window);

        // Phase 2: armed Approve — close request は受理され Destroyed。
        let mut approve_requested = false;
        let mut destroyed_seen = false;
        if close_seen {
            gui.arm_close_response(window, CloseDecision::Approve);
            if let Err(error) = gui.request_close(window) {
                return Ok(not_run(format!(
                    "second request_close unavailable: {error}"
                )));
            }
            approve_requested = true;
            destroyed_seen = settle_until(
                gui,
                |g| {
                    g.window_events(window)
                        .contains(&WindowLifecycleEvent::Destroyed)
                },
                50,
            )?;
        }
        let final_events = gui.window_events(window);
        let gone = !gui.windows().contains(&window);

        let veto_ok = close_seen && alive_after_veto;
        let approve_ok = approve_requested && destroyed_seen && gone;
        let ok = veto_ok && approve_ok;
        let mut result = ScenarioOutcome::new(if ok {
            ScenarioVerdict::Pass
        } else if !close_seen {
            ScenarioVerdict::NotRun
        } else {
            ScenarioVerdict::Fail
        });
        if !close_seen {
            result.detail =
                Some("CloseRequested was not observed within the settle budget".to_string());
        } else if !ok {
            result.detail = Some(
                "window close lifecycle diverged: veto did not keep the window alive or approve did not destroy it"
                    .to_string(),
            );
        }
        result.expected = Some(json!({
            "geometry_observed": true,
            "veto_keeps_window": true,
            "approve_destroys_window": true,
        }));
        result.observed = Some(json!({
            "geometry": geometry,
            "close_requested_seen": close_seen,
            "alive_after_veto": alive_after_veto,
            "approve_requested": approve_requested,
            "destroyed_seen": destroyed_seen,
            "window_retired": gone,
            "events_after_veto": lifecycle_events_json(&after_veto_events),
            "events_final": lifecycle_events_json(&final_events),
        }));
        Ok(result)
    })
}

// ---------------------------------------------------------------------
// window lifecycle helpers
// ---------------------------------------------------------------------

/// `WindowLifecycleEvent` 列を observed JSON へ写す。
/// enum は `non_exhaustive` — 未知 variant は `"unknown"` として
/// 正直に記録する(`OsInputOutcome` の `op_json` と同じ規約)。
fn lifecycle_events_json(events: &[WindowLifecycleEvent]) -> Value {
    events
        .iter()
        .map(|event| match event {
            WindowLifecycleEvent::Created => json!({ "event": "created" }),
            WindowLifecycleEvent::Ready => json!({ "event": "ready" }),
            WindowLifecycleEvent::Resized { width, height } => {
                json!({ "event": "resized", "width": width, "height": height })
            }
            WindowLifecycleEvent::Moved { x, y } => {
                json!({ "event": "moved", "x": x, "y": y })
            }
            WindowLifecycleEvent::Focused(focused) => {
                json!({ "event": "focused", "focused": focused })
            }
            WindowLifecycleEvent::ScaleFactorChanged { factor } => {
                json!({ "event": "scale_factor_changed", "factor": factor })
            }
            WindowLifecycleEvent::CloseRequested => {
                json!({ "event": "close_requested" })
            }
            WindowLifecycleEvent::Destroyed => json!({ "event": "destroyed" }),
            _ => json!({ "event": "unknown" }),
        })
        .collect::<Vec<_>>()
        .into()
}

// ---------------------------------------------------------------------
// OS input outcome helpers
// ---------------------------------------------------------------------

/// `OsInputOutcome` を observed JSON 用の `(tag, detail)` へ写す。
/// enum は `non_exhaustive` — 未知 variant は `"unknown"` として
/// 正直に記録し、`Injected` 扱いしない。
fn op_json(outcome: &OsInputOutcome) -> Value {
    match outcome {
        OsInputOutcome::Injected {
            action,
            commanded,
            cursor,
            detail,
        } => json!({
            "tag": "injected",
            "action": action,
            "commanded": commanded,
            "cursor": cursor,
            "detail": detail,
        }),
        OsInputOutcome::Unsupported { reason } => json!({
            "tag": "unsupported",
            "detail": reason,
        }),
        OsInputOutcome::EnvironmentBlocked { detail } => json!({
            "tag": "environment_blocked",
            "detail": detail,
        }),
        OsInputOutcome::NotRun { reason } => json!({
            "tag": "not_run",
            "detail": reason,
        }),
        _ => json!({ "tag": "unknown" }),
    }
}

/// 非 `Injected` outcome を verdict へ写した `ScenarioOutcome`。
/// `EnvironmentBlocked` は `observed.environment_blocked` を立てた
/// `NotRun`(環境起因を GUI fail にしない)、`Unsupported` は
/// `Unsupported`、`NotRun`/未知は `NotRun`。
fn gate_outcome(ops: &Value, outcome: &OsInputOutcome) -> ScenarioOutcome {
    let mut result = match outcome {
        OsInputOutcome::Unsupported { reason } => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::Unsupported);
            result.detail = Some(format!("os input unsupported: {reason}"));
            result
        }
        OsInputOutcome::EnvironmentBlocked { detail } => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            result.detail = Some(format!("os input environment blocked: {detail}"));
            result
        }
        OsInputOutcome::NotRun { reason } => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            result.detail = Some(format!("os input precondition unmet: {reason}"));
            result
        }
        _ => {
            let mut result = ScenarioOutcome::new(ScenarioVerdict::NotRun);
            result.detail = Some("unrecognized OsInputOutcome variant".to_string());
            result
        }
    };
    let blocked = matches!(outcome, OsInputOutcome::EnvironmentBlocked { .. });
    result.observed = Some(json!({
        "ops": ops,
        "environment_blocked": blocked,
    }));
    result
}

// ---------------------------------------------------------------------
// blocked / probe path
// ---------------------------------------------------------------------

/// session が開始できなかった場合の fail-closed reports — catalog
/// 全 case を `NotRun` + `observed.environment_blocked` で記録する。
/// `environment_kind` は "no real environment produced this" の
/// 正直な bucket(`deterministic-backend`)で、`real-window` は
/// 絶対に主張しない。
fn blocked_reports(
    repo_sha: &Option<String>,
    detail: &str,
    lane: &str,
    cleanup: Value,
) -> Vec<ScenarioReport> {
    let run_id = RunId::new(RUN_ID);
    CASES
        .iter()
        .map(|case| {
            let mut report = ScenarioReport::new(
                run_id.clone(),
                ScenarioId::new(case.scenario),
                Some(CaseId::new(case.case)),
                ScenarioDriver::RealOs,
            );
            report.required = required_capabilities(case);
            report.verdict = ScenarioVerdict::NotRun;
            report.detail = Some(detail.to_string());
            report.observed = Some(json!({
                "observed": "environment_blocked",
                "detail": detail,
            }));
            report.environment = Some(environment_json("deterministic-backend", repo_sha, lane));
            report.cleanup = Some(cleanup.clone());
            report
        })
        .collect()
}

/// catalog 定義そのものの fail-closed 検査。件数 pin、id の空値・
/// 重複、capability 名、window close の終端配置を実行前に検査する。
/// ここで拒否した catalog は live/blocked どちらでも証拠を作らない。
fn catalog_definition_violations() -> Vec<String> {
    let mut violations = Vec::new();
    if CASES.len() != EXPECTED_SCENARIO_CASE_COUNT {
        violations.push(format!(
            "catalog size {} does not match pinned count {}",
            CASES.len(),
            EXPECTED_SCENARIO_CASE_COUNT
        ));
    }

    let mut ids = BTreeSet::new();
    for case in CASES {
        let label = format!("{}/{}", case.scenario, case.case);
        if case.scenario.is_empty() || case.case.is_empty() {
            violations.push(format!("{label}: empty scenario or case id"));
        }
        if !ids.insert((case.scenario, case.case)) {
            violations.push(format!("{label}: duplicate catalog id"));
        }
        let real_os_only = case.scenario.starts_with("al.real-os.");
        if real_os_only && (case.fake_filter.is_some() || case.gpui_filter.is_some()) {
            violations.push(format!("{label}: real-os-only case has fake/gpui filters"));
        }
        if !real_os_only && (case.fake_filter.is_none() || case.gpui_filter.is_none()) {
            violations.push(format!(
                "{label}: driver-neutral case lacks fake/gpui filters"
            ));
        }
        let mut capabilities = BTreeSet::new();
        for name in case.required {
            if scenario_capability(name).is_none() {
                violations.push(format!("{label}: unknown capability {name}"));
            }
            if !capabilities.insert(name) {
                violations.push(format!("{label}: duplicate capability {name}"));
            }
        }
    }

    match CASES.last() {
        Some(case) if case.scenario == "al.real-os.window" && case.case == "close-veto-approve" => {
        }
        _ => violations
            .push("window close-veto-approve must remain the final catalog case".to_string()),
    }
    violations
}

/// live/blocked どちらの report 列も catalog の件数・順序・id・
/// required capability に一致することを検査する。live path が手動の
/// behavior push を catalog から drift させた場合は lane を失敗にする。
fn report_catalog_violations(reports: &[ScenarioReport]) -> Vec<String> {
    let mut violations = Vec::new();
    if reports.len() != CASES.len() {
        violations.push(format!(
            "report count {} does not match catalog size {}",
            reports.len(),
            CASES.len()
        ));
    }
    for (case, report) in CASES.iter().zip(reports.iter()) {
        let label = format!("{}/{}", case.scenario, case.case);
        if report.scenario.as_str() != case.scenario {
            violations.push(format!("{label}: scenario id drift"));
        }
        if report.case.as_ref().map(CaseId::as_str) != Some(case.case) {
            violations.push(format!("{label}: case id drift"));
        }
        if report.required != required_capabilities(case) {
            violations.push(format!("{label}: required capabilities drifted"));
        }
    }
    violations
}

/// `--blocked-probe` 出力の形状自己検査。全件 `NotRun` + `RealOs`
/// driver + `observed.environment_blocked`、かつ `environment_kind`
/// が `real-window` を主張しないことを検査する(空 = 合格)。
fn blocked_probe_violations(reports: &[ScenarioReport]) -> Vec<String> {
    let mut violations = Vec::new();
    for (case, report) in CASES.iter().zip(reports.iter()) {
        let label = format!("{}/{}", case.scenario, case.case);
        if report.driver != ScenarioDriver::RealOs {
            violations.push(format!("{label}: driver is not RealOs"));
        }
        if report.verdict != ScenarioVerdict::NotRun {
            violations.push(format!(
                "{label}: verdict {:?} is not NotRun",
                report.verdict
            ));
        }
        let observed_ok = report
            .observed
            .as_ref()
            .and_then(|observed| observed["observed"].as_str())
            == Some("environment_blocked");
        if !observed_ok {
            violations.push(format!("{label}: observed.environment_blocked missing"));
        }
        let kind = report
            .environment
            .as_ref()
            .and_then(|env| env["environment_kind"].as_str());
        match kind {
            Some("real-window") => {
                violations.push(format!("{label}: claims environment_kind=real-window"));
            }
            Some(_) => {}
            None => violations.push(format!("{label}: environment_kind missing")),
        }
    }
    violations
}

// ---------------------------------------------------------------------
// JSONL rendering (ruviform-plugin-dock-test `jsonl.rs` と同形)
// ---------------------------------------------------------------------

/// `run` header 1 行 + report 毎の `case` 行。`targets` は adapter
/// 内部 id のため JSONL 証拠面へ出さない(plugin-dock 先例どおり)。
fn render_jsonl(
    run_id: &str,
    lane: &str,
    repo_sha: Option<&str>,
    reports: &[ScenarioReport],
) -> String {
    let header = json!({
        "type": "run",
        "run_id": run_id,
        "lane": lane,
        "repo": { "sha": repo_sha },
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    });
    let mut out = format!(
        "{}\n",
        serde_json::to_string(&header).unwrap_or_else(|_| "{}".to_string())
    );
    for report in reports {
        out.push_str(&case_line(report));
        out.push('\n');
    }
    out
}

/// `ScenarioReport` の公開 field を 1 `case` 行へ投影する。
fn case_line(report: &ScenarioReport) -> String {
    let object = Map::from_iter([
        ("type".to_string(), json!("case")),
        ("run_id".to_string(), json!(report.run_id)),
        ("scenario".to_string(), json!(report.scenario)),
        (
            "case".to_string(),
            report.case.as_ref().map_or(Value::Null, |case| json!(case)),
        ),
        ("driver".to_string(), json!(report.driver)),
        (
            "capabilities".to_string(),
            json!(report.capabilities.iter().collect::<Vec<_>>()),
        ),
        (
            "required".to_string(),
            json!(report.required.iter().collect::<Vec<_>>()),
        ),
        ("verdict".to_string(), json!(report.verdict)),
        (
            "expected".to_string(),
            report.expected.clone().unwrap_or(Value::Null),
        ),
        (
            "observed".to_string(),
            report.observed.clone().unwrap_or(Value::Null),
        ),
        ("evidence".to_string(), json!(report.evidence)),
        (
            "environment".to_string(),
            report.environment.clone().unwrap_or(Value::Null),
        ),
        (
            "detail".to_string(),
            report.detail.clone().map_or(Value::Null, Value::String),
        ),
        (
            "timeout".to_string(),
            report.timeout.map_or(Value::Null, |timeout| {
                json!({
                    "budget_ms": timeout.budget_ms,
                    "elapsed_ms": timeout.elapsed_ms,
                    "timed_out": timeout.timed_out,
                })
            }),
        ),
        (
            "cleanup".to_string(),
            report.cleanup.clone().unwrap_or(Value::Null),
        ),
    ]);
    serde_json::to_string(&Value::Object(object)).unwrap_or_else(|_| "{}".to_string())
}

/// case/environment 共通の JSON。`environment_kind` は
/// `real-window`(live session が実際に走った場合)か
/// `deterministic-backend`(blocked — 実環境がこの証拠を生まなかった
/// 正直な bucket)のいずれか。`repo_sha` は `GITHUB_SHA` →
/// `git rev-parse HEAD` → `null` の順で、推測しない。
fn environment_json(kind: &str, repo_sha: &Option<String>, lane: &str) -> Value {
    json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "environment_kind": kind,
        "repo_sha": repo_sha,
        "lane": lane,
    })
}

/// repo commit SHA: `GITHUB_SHA`(CI) → `git rev-parse HEAD` → `None`
/// (honest `null`、plugin-dock `repo_sha` と同じ順序)。
fn repo_sha() -> Option<String> {
    if let Ok(sha) = env::var("GITHUB_SHA") {
        return Some(sha);
    }
    Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|sha| sha.trim().to_string())
        .filter(|sha| !sha.is_empty())
}

// ---------------------------------------------------------------------
// click input script tests
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum StepKind {
        Injected,
        NotRun,
        Unsupported,
        EnvironmentBlocked,
        Err,
    }

    const STEP_KINDS: [StepKind; 5] = [
        StepKind::Injected,
        StepKind::NotRun,
        StepKind::Unsupported,
        StepKind::EnvironmentBlocked,
        StepKind::Err,
    ];

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum MoveKind {
        Injected,
        InjectedMissingAim,
        InjectedMismatchedAim,
        NotRun,
        Unsupported,
        EnvironmentBlocked,
        Err,
    }

    const MOVE_KINDS: [MoveKind; 7] = [
        MoveKind::Injected,
        MoveKind::InjectedMissingAim,
        MoveKind::InjectedMismatchedAim,
        MoveKind::NotRun,
        MoveKind::Unsupported,
        MoveKind::EnvironmentBlocked,
        MoveKind::Err,
    ];

    fn injected(
        action: &'static str,
        commanded: Option<(i32, i32)>,
        cursor: Option<(i32, i32)>,
    ) -> OsInputOutcome {
        OsInputOutcome::Injected {
            action,
            commanded,
            cursor,
            detail: format!("{action} injected"),
        }
    }

    fn step_result(kind: StepKind, step: ClickStep) -> Result<OsInputOutcome, ScenarioError> {
        match kind {
            StepKind::Injected => Ok(injected(
                step.op_name(),
                (step == ClickStep::Move).then_some((10, 11)),
                (step == ClickStep::Move).then_some((10, 11)),
            )),
            StepKind::NotRun => Ok(OsInputOutcome::NotRun {
                reason: format!("{} precondition", step.op_name()),
            }),
            StepKind::Unsupported => Ok(OsInputOutcome::Unsupported {
                reason: format!("{} unsupported", step.op_name()),
            }),
            StepKind::EnvironmentBlocked => Ok(OsInputOutcome::EnvironmentBlocked {
                detail: format!("{} blocked", step.op_name()),
            }),
            StepKind::Err => Err(ScenarioError::Driver(format!(
                "{} send failed",
                step.op_name()
            ))),
        }
    }

    fn move_result(kind: MoveKind) -> Result<OsInputOutcome, ScenarioError> {
        match kind {
            MoveKind::Injected => step_result(StepKind::Injected, ClickStep::Move),
            MoveKind::InjectedMissingAim => Ok(injected("pointer-move", None, Some((10, 11)))),
            MoveKind::InjectedMismatchedAim => {
                Ok(injected("pointer-move", Some((10, 11)), Some((10, 14))))
            }
            MoveKind::NotRun => step_result(StepKind::NotRun, ClickStep::Move),
            MoveKind::Unsupported => step_result(StepKind::Unsupported, ClickStep::Move),
            MoveKind::EnvironmentBlocked => {
                step_result(StepKind::EnvironmentBlocked, ClickStep::Move)
            }
            MoveKind::Err => step_result(StepKind::Err, ClickStep::Move),
        }
    }

    struct MockClick {
        foregrounds: VecDeque<Result<bool, ScenarioError>>,
        move_result: Result<OsInputOutcome, ScenarioError>,
        down_result: Result<OsInputOutcome, ScenarioError>,
        up_result: Result<OsInputOutcome, ScenarioError>,
        calls: Vec<ClickStep>,
        foreground_calls: usize,
    }

    impl MockClick {
        fn new(
            move_result: Result<OsInputOutcome, ScenarioError>,
            down_result: Result<OsInputOutcome, ScenarioError>,
            up_result: Result<OsInputOutcome, ScenarioError>,
        ) -> Self {
            Self {
                foregrounds: VecDeque::from([Ok(true), Ok(true)]),
                move_result,
                down_result,
                up_result,
                calls: Vec::new(),
                foreground_calls: 0,
            }
        }
    }

    fn mock_foreground(context: &mut MockClick) -> Result<bool, ScenarioError> {
        context.foreground_calls += 1;
        context.foregrounds.pop_front().unwrap_or(Ok(true))
    }

    fn mock_perform(
        context: &mut MockClick,
        step: ClickStep,
    ) -> Result<OsInputOutcome, ScenarioError> {
        context.calls.push(step);
        match step {
            ClickStep::Move => context.move_result.clone(),
            ClickStep::Down => context.down_result.clone(),
            ClickStep::Up => context.up_result.clone(),
        }
    }

    fn run_mock_click(context: &mut MockClick, input_safe: &mut bool) -> ClickSeek {
        click_seek(input_safe, context, mock_foreground, mock_perform)
    }

    fn click_ops(click: &ClickSeek) -> &Value {
        match click {
            ClickSeek::Complete(evidence) => &evidence.ops_json,
            ClickSeek::Incomplete { outcome, .. } => outcome
                .observed
                .as_ref()
                .and_then(|observed| observed.get("ops"))
                .expect("incomplete click carries ops evidence"),
        }
    }

    fn gate_verdict(kind: StepKind) -> ScenarioVerdict {
        match kind {
            StepKind::Unsupported => ScenarioVerdict::Unsupported,
            _ => ScenarioVerdict::NotRun,
        }
    }

    #[test]
    fn click_seek_matrix_sequences_inputs_and_stops_after_unconfirmed_release() {
        let mut combinations = 0usize;
        for move_kind in MOVE_KINDS {
            for down_kind in STEP_KINDS {
                for up_kind in STEP_KINDS {
                    combinations += 1;
                    let mut context = MockClick::new(
                        move_result(move_kind),
                        step_result(down_kind, ClickStep::Down),
                        step_result(up_kind, ClickStep::Up),
                    );
                    let mut input_safe = true;
                    let click = run_mock_click(&mut context, &mut input_safe);

                    let move_injected = move_kind == MoveKind::Injected;
                    let down_injected = down_kind == StepKind::Injected;
                    let up_injected = up_kind == StepKind::Injected;
                    let unconfirmed_aim = matches!(
                        move_kind,
                        MoveKind::InjectedMissingAim | MoveKind::InjectedMismatchedAim
                    );
                    let mut expected_calls =
                        vec![ClickStep::Move; if unconfirmed_aim { 3 } else { 1 }];
                    if move_injected {
                        expected_calls.push(ClickStep::Down);
                        if down_injected {
                            expected_calls.push(ClickStep::Up);
                        }
                    }
                    assert_eq!(
                        context.calls, expected_calls,
                        "move={move_kind:?} down={down_kind:?} up={up_kind:?}"
                    );

                    let complete = move_injected && down_injected && up_injected;
                    assert_eq!(matches!(click, ClickSeek::Complete(_)), complete);
                    let route_count = usize::from(matches!(click, ClickSeek::Complete(_)));
                    assert_eq!(route_count, usize::from(complete));

                    let must_stop = move_injected
                        && (down_kind == StepKind::Err || (down_injected && !up_injected));
                    assert_eq!(!input_safe, must_stop);

                    let ops = click_ops(&click).as_object().expect("ops object");
                    let expected_key_count = usize::from(expected_calls.contains(&ClickStep::Move))
                        + usize::from(expected_calls.contains(&ClickStep::Down))
                        + usize::from(expected_calls.contains(&ClickStep::Up));
                    assert_eq!(ops.len(), expected_key_count);
                    for step in &expected_calls {
                        assert!(ops.contains_key(step.op_name()));
                    }
                    assert_eq!(
                        ops.contains_key(ClickStep::Down.op_name()),
                        expected_calls.contains(&ClickStep::Down),
                        "unexecuted down must not be recorded"
                    );
                    assert_eq!(
                        ops.contains_key(ClickStep::Up.op_name()),
                        expected_calls.contains(&ClickStep::Up),
                        "unexecuted up must not be recorded"
                    );

                    if let ClickSeek::Incomplete { outcome, .. } = &click {
                        let expected_verdict = if move_kind == MoveKind::Err {
                            ScenarioVerdict::Fail
                        } else if move_kind != MoveKind::Injected {
                            match move_kind {
                                MoveKind::Unsupported => ScenarioVerdict::Unsupported,
                                _ => ScenarioVerdict::NotRun,
                            }
                        } else if down_kind == StepKind::Err {
                            ScenarioVerdict::Fail
                        } else if !down_injected {
                            gate_verdict(down_kind)
                        } else {
                            ScenarioVerdict::Fail
                        };
                        assert_eq!(outcome.verdict, expected_verdict);
                    }
                }
            }
        }
        assert_eq!(combinations, 175);
    }

    #[test]
    fn aim_retry_can_recover_before_down() {
        let mut context = MockClick::new(
            step_result(StepKind::Injected, ClickStep::Move),
            step_result(StepKind::Injected, ClickStep::Down),
            step_result(StepKind::Injected, ClickStep::Up),
        );
        let mut input_safe = true;
        let click = click_seek(
            &mut input_safe,
            &mut context,
            mock_foreground,
            |context, step| {
                if step != ClickStep::Move {
                    return mock_perform(context, step);
                }
                context.calls.push(step);
                if context
                    .calls
                    .iter()
                    .filter(|seen| **seen == ClickStep::Move)
                    .count()
                    == 1
                {
                    move_result(MoveKind::InjectedMismatchedAim)
                } else {
                    context.move_result.clone()
                }
            },
        );
        assert_eq!(
            context.calls,
            [
                ClickStep::Move,
                ClickStep::Move,
                ClickStep::Down,
                ClickStep::Up,
            ]
        );
        assert!(matches!(click, ClickSeek::Complete(_)));
        let ops = click_ops(&click);
        assert_eq!(ops["pointer-move"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn aim_mismatch_and_missing_readback_stop_before_down() {
        for move_kind in [
            MoveKind::InjectedMissingAim,
            MoveKind::InjectedMismatchedAim,
        ] {
            let mut context = MockClick::new(
                move_result(move_kind),
                step_result(StepKind::Injected, ClickStep::Down),
                step_result(StepKind::Injected, ClickStep::Up),
            );
            let mut input_safe = true;
            let click = run_mock_click(&mut context, &mut input_safe);
            assert_eq!(
                context.calls,
                [ClickStep::Move, ClickStep::Move, ClickStep::Move]
            );
            let ClickSeek::Incomplete { outcome, .. } = click else {
                panic!("unconfirmed aim must not complete")
            };
            assert_eq!(outcome.verdict, ScenarioVerdict::NotRun);
            assert!(
                outcome
                    .detail
                    .as_deref()
                    .is_some_and(|detail| detail.contains("aim not confirmed"))
            );
            let observed = outcome.observed.expect("aim outcome evidence");
            assert!(
                !observed["aim"]["matched"]
                    .as_bool()
                    .expect("aim matched bool")
            );
            assert_eq!(observed["environment_blocked"], true);
            assert!(observed["ops"].get("mouse-down").is_none());
        }
    }

    #[test]
    fn foreground_loss_stops_input_before_click_and_noninjected_down_after_aim() {
        let mut before = MockClick::new(
            step_result(StepKind::Injected, ClickStep::Move),
            step_result(StepKind::Injected, ClickStep::Down),
            step_result(StepKind::Injected, ClickStep::Up),
        );
        before.foregrounds = VecDeque::from([Ok(false)]);
        let mut input_safe = true;
        let click = run_mock_click(&mut before, &mut input_safe);
        assert_eq!(before.foreground_calls, 1);
        assert_eq!(before.calls, []);
        let ClickSeek::Incomplete { outcome, .. } = click else {
            panic!("foreground loss must not complete")
        };
        assert_eq!(outcome.verdict, ScenarioVerdict::NotRun);
        assert_eq!(
            outcome.observed.expect("foreground evidence")["environment_blocked"],
            true
        );

        let mut after_aim = MockClick::new(
            step_result(StepKind::Injected, ClickStep::Move),
            step_result(StepKind::NotRun, ClickStep::Down),
            step_result(StepKind::Injected, ClickStep::Up),
        );
        let mut input_safe = true;
        let click = run_mock_click(&mut after_aim, &mut input_safe);
        assert_eq!(after_aim.foreground_calls, 1);
        assert_eq!(after_aim.calls, [ClickStep::Move, ClickStep::Down]);
        let ClickSeek::Incomplete { outcome, .. } = click else {
            panic!("non-injected down after aim must not complete")
        };
        assert_eq!(outcome.verdict, ScenarioVerdict::NotRun);
    }

    #[test]
    fn foreground_observation_error_is_fail_not_notrun() {
        let mut context = MockClick::new(
            step_result(StepKind::Injected, ClickStep::Move),
            step_result(StepKind::Injected, ClickStep::Down),
            step_result(StepKind::Injected, ClickStep::Up),
        );
        context.foregrounds =
            VecDeque::from([Err(ScenarioError::Driver("foreground read failed".into()))]);
        let mut input_safe = true;
        let click = run_mock_click(&mut context, &mut input_safe);
        assert_eq!(context.calls, []);
        let ClickSeek::Incomplete { outcome, .. } = click else {
            panic!("foreground observation error must not complete")
        };
        assert_eq!(outcome.verdict, ScenarioVerdict::Fail);
    }

    #[test]
    fn prior_unconfirmed_release_blocks_all_later_input() {
        let mut context = MockClick::new(
            step_result(StepKind::Injected, ClickStep::Move),
            step_result(StepKind::Injected, ClickStep::Down),
            step_result(StepKind::Injected, ClickStep::Up),
        );
        let mut input_safe = false;
        let click = run_mock_click(&mut context, &mut input_safe);
        assert_eq!(context.calls, []);
        assert_eq!(context.foreground_calls, 0);
        let ClickSeek::Incomplete {
            outcome,
            mouse_release,
        } = click
        else {
            panic!("prior unconfirmed release must not complete")
        };
        assert_eq!(outcome.verdict, ScenarioVerdict::NotRun);
        assert_eq!(mouse_release, MouseRelease::Unconfirmed);
        assert_eq!(
            outcome.observed.expect("blocking evidence")["reason"],
            "prior_release_unconfirmed"
        );
    }

    #[test]
    fn end_key_records_exactly_one_real_key_result() {
        for kind in STEP_KINDS {
            let mut ops_json = json!({});
            let aim = json!({"matched": true});
            let mut calls = 0usize;
            let result = press_end_key(&mut (), &mut ops_json, &aim, |_| {
                calls += 1;
                match kind {
                    StepKind::Injected => Ok(OsInputOutcome::Injected {
                        action: "key-press",
                        commanded: None,
                        cursor: None,
                        detail: "End injected".to_string(),
                    }),
                    StepKind::NotRun => Ok(OsInputOutcome::NotRun {
                        reason: "focus missing".to_string(),
                    }),
                    StepKind::Unsupported => Ok(OsInputOutcome::Unsupported {
                        reason: "no backend".to_string(),
                    }),
                    StepKind::EnvironmentBlocked => Ok(OsInputOutcome::EnvironmentBlocked {
                        detail: "preflight ineffective".to_string(),
                    }),
                    StepKind::Err => Err(ScenarioError::Driver("partial key send".to_string())),
                }
            });
            assert_eq!(calls, 1);
            assert!(ops_json.get("key-end").is_some());
            match kind {
                StepKind::Injected => assert!(result.is_ok()),
                StepKind::Unsupported => {
                    assert_eq!(result.unwrap_err().verdict, ScenarioVerdict::Unsupported)
                }
                StepKind::NotRun | StepKind::EnvironmentBlocked => {
                    assert_eq!(result.unwrap_err().verdict, ScenarioVerdict::NotRun)
                }
                StepKind::Err => assert_eq!(result.unwrap_err().verdict, ScenarioVerdict::Fail),
            }
        }
    }
}
