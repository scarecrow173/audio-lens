//! production `DesktopSession`/`AlGuiService` へ scenario intent を接続する
//! test-only bridge。

use std::path::PathBuf;

use al_core::JobId;
use al_gui::view::desktop::desktop_screen_with_navigation;
use al_gui::view::screen::{
    METER_KEY, RULER_KEY, SEEK_KEY, SPECTROGRAM_KEY, WAVEFORM_KEY, ZOOM_IN_KEY, ZOOM_OUT_KEY,
    ZOOM_RESET_KEY,
};
use al_gui::view::source::WaveformView;
use al_gui::view::workspace::workspace_screen_with_navigation;
use al_gui::{AlGuiService, DesktopSession};
use al_service::dataset::DatasetSession;
use al_service::jobs::JobService;
use al_testkit::temp::TempDir;
use ruviform_ui::behavior::CommandPhase;
use ruviform_ui::view::{ComponentKey, ComponentSpec, ViewSpec, WaveformBin};
use ruviform_ui::{
    DataRegistry, DriverEvent, Event, Intent, UiRuntime, WindowDriver, WindowId, WindowLifecycle,
    WindowSpec,
};
use ruviform_ui_test::{FakeDriver, MintedIntent, ScenarioTarget, SemanticGuiTest};
use ruviform_viz::source::SpectrumSource;
use ruviform_viz::{FrameGrid, SampleTimebase};
use serde_json::{Value, json};

use super::make_job_seconds;

/// 長尺 synthetic job と production runtime/session を束ねる fixture。
/// adapter 側の window id に合わせた capture-only `FakeDriver` で
/// `DesktopSession` が配送する receipt event を回収する。
pub struct ProductionTimeline {
    /// job/dataset の基底 tempdir。
    pub dir: TempDir,
    /// job base dir。
    pub base: PathBuf,
    /// fixture job。
    pub job_id: JobId,
    /// 先頭 input id。
    pub input_id: String,
    /// 入力 source の長さ(秒)。
    pub duration_s: f64,
    /// production session。runtime には production `AlGuiService` を登録済み。
    pub session: DesktopSession,
    dataset_root: PathBuf,
    driver: FakeDriver,
    last_reprojection_ms: Option<u128>,
}

impl ProductionTimeline {
    /// `seconds` 秒の capture job を作り、選択済み session を返す。
    pub fn new(seconds: usize) -> Self {
        let dir = TempDir::new("al-production-timeline");
        let base = dir.join("jobs");
        let job_id = make_job_seconds(&base, &dir.join("cap.wav"), seconds);
        let jobs = JobService::new(&base);
        let inspection = jobs.inspect(&job_id).expect("fixture job inspects");
        let input_id = inspection.manifest.inputs[0].input_id.as_str().to_string();
        let dataset_root = jobs.dataset_dir(&job_id);
        let dataset = DatasetSession::open(&dataset_root).expect("fixture dataset opens");
        let waveform = WaveformView::open(&dataset, &input_id).expect("fixture waveform opens");
        let duration_s = waveform.frames as f64 / f64::from(waveform.sample_rate);

        let mut runtime = UiRuntime::new(DataRegistry::new());
        runtime
            .register_service(AlGuiService::with_base_dir(&base))
            .expect("production service registers");
        let mut session = DesktopSession::new(runtime);
        session.set_selected_job(Some(job_id.clone()));

        Self {
            dir,
            base,
            job_id,
            input_id,
            duration_s,
            session,
            dataset_root,
            driver: FakeDriver::new(),
            last_reprojection_ms: None,
        }
    }

    /// 現在の production navigation state で desktop screen を再射影する。
    pub fn screen(&self) -> ViewSpec {
        desktop_screen_with_navigation(
            Some(&self.base),
            Some(&self.job_id),
            self.session.timeline(),
        )
    }

    /// Source tab を最初に表示する workspace screen。実 OS window では
    /// desktop root Tabs の非表示 Dataset tab ではなく、この spec を
    /// mount して Seek/zoom を実際に visible にする。payload oracle は
    /// 引き続き production desktop 再射影 `screen()` を検査する。
    pub fn visible_workspace_screen(&self) -> ViewSpec {
        let dataset = DatasetSession::open(&self.dataset_root).expect("fixture dataset opens");
        workspace_screen_with_navigation(&dataset, &self.input_id, self.session.timeline())
            .expect("fixture workspace projects")
    }

    /// adapter が drain した binding-minted intent を GPUI と同じ envelope で
    /// production session へ送る。返り値は session が view へ配送した
    /// event と、`projection_dirty` 時だけ再射影した screen。
    pub fn route_minted(
        &mut self,
        window: WindowId,
        minted: &[MintedIntent],
    ) -> (Vec<Event>, Option<ViewSpec>) {
        self.ensure_window(window);
        let mut events = Vec::new();
        for minted in minted {
            let intent = Intent::new(
                minted.command_id.clone(),
                al_gui::command::COMMAND_INTENT_OP,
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
        self.last_reprojection_ms = None;
        let updated = self.session.take_projection_dirty().then(|| {
            let started = std::time::Instant::now();
            let screen = self.screen();
            self.last_reprojection_ms = Some(started.elapsed().as_millis());
            screen
        });
        (events, updated)
    }

    /// 再射影 spec の timeline payload が production navigation state と
    /// dataset source から独立に導いた範囲・bins と一致するかを検査する。
    pub fn check_screen(&self, spec: &ViewSpec) -> (bool, Value) {
        let mut checks = Vec::new();
        let mut ok = true;
        let mut check = |name: &str, pass: bool, detail: Value| {
            ok &= pass;
            checks.push(json!({ "name": name, "pass": pass, "detail": detail }));
        };

        let payload = match timeline_payload(spec) {
            Ok(payload) => payload,
            Err(error) => {
                check("payload-present", false, json!(error));
                return (false, json!({ "checks": checks }));
            }
        };
        let viewport_s = self.session.timeline().viewport(self.duration_s);
        let dataset = DatasetSession::open(&self.dataset_root).expect("fixture dataset opens");
        let waveform =
            WaveformView::open(&dataset, &self.input_id).expect("fixture waveform opens");
        let expected_audio = waveform.read_frames(viewport_s.start, viewport_s.end);
        let expected_bins = waveform
            .window(
                0,
                viewport_s.start,
                viewport_s.end,
                payload.waveform_bins.len().max(1),
            )
            .expect("fixture waveform bins resolve");
        let spectrum_info = dataset
            .spectrum(&self.input_id, 0)
            .expect("fixture spectrum opens")
            .info();
        let spectrum = brute_force_spectrum_frames(
            &spectrum_info.grid,
            spectrum_info.sample_rate,
            spectrum_info.frames,
            viewport_s.start,
            viewport_s.end,
        );

        check(
            "waveform-viewport",
            payload.waveform_viewport == expected_audio,
            range_json(&payload.waveform_viewport, &expected_audio),
        );
        check(
            "ruler-viewport",
            payload.ruler_viewport == expected_audio,
            range_json(&payload.ruler_viewport, &expected_audio),
        );
        check(
            "meter-viewport",
            payload.meter_viewport == expected_audio,
            range_json(&payload.meter_viewport, &expected_audio),
        );
        let ticks_inside = payload
            .ruler_ticks
            .iter()
            .all(|at| expected_audio.start as f64 <= *at && *at <= expected_audio.end as f64);
        check(
            "ruler-ticks-inside-viewport",
            ticks_inside,
            json!({ "count": payload.ruler_ticks.len() }),
        );
        check(
            "waveform-bins-bit-exact",
            waveform_bins_bit_exact(&payload.waveform_bins, &expected_bins),
            json!({ "bins": payload.waveform_bins.len() }),
        );
        check(
            "spectrogram-frame-range",
            payload.spectrogram_frames == Some(spectrum.clone()),
            json!({
                "actual": payload.spectrogram_frames.as_ref().map(|r| [r.start, r.end]),
                "expected": [spectrum.start, spectrum.end],
            }),
        );
        let mut actions: Vec<&str> = payload
            .zoom_buttons
            .iter()
            .map(|(_, action)| action.as_str())
            .collect();
        actions.sort_unstable();
        check(
            "zoom-buttons",
            actions == ["zoom-in", "zoom-out", "zoom-reset"],
            json!({ "buttons": payload.zoom_buttons }),
        );

        (
            ok,
            json!({
                "checks": checks,
                "viewport_s": [viewport_s.start, viewport_s.end],
                "audio_frames": [expected_audio.start, expected_audio.end],
                "spectrogram_frames": [spectrum.start, spectrum.end],
            }),
        )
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

/// Seek gesture routing の oracle 結果。
pub struct RoutedSeek {
    /// Commit が navigation state を変えたときの再射影 spec。
    /// 同じ位置への Commit は製品契約どおり再射影しないため `None`。
    pub update: Option<ViewSpec>,
    /// production session が view へ配送した receipt event(時系列順)。
    pub events: Vec<Event>,
    /// report evidence へそのまま載せる JSON。
    pub evidence: Value,
}

/// Begin/Preview は再射影せず、Commit の applied receipt だけが
/// production navigation state と viewport payload を更新する oracle。
/// scenario adapter から得た binding-minted intent を検査・配送する。
pub fn route_seek_intents(
    fixture: &mut ProductionTimeline,
    window: WindowId,
    intents: &[MintedIntent],
) -> Result<RoutedSeek, String> {
    let lifecycle: Vec<MintedIntent> = intents
        .iter()
        .filter(|m| {
            !matches!(
                m.intent,
                ruviform_ui::behavior::CommandIntent::Commit { .. }
            )
        })
        .cloned()
        .collect();
    let commits: Vec<MintedIntent> = intents
        .iter()
        .filter(|m| {
            matches!(
                m.intent,
                ruviform_ui::behavior::CommandIntent::Commit { .. }
            )
        })
        .cloned()
        .collect();
    if commits.len() != 1 || lifecycle.len() + 1 != intents.len() {
        return Err(format!(
            "expected one commit plus lifecycle intents, got {} commit / {} total",
            commits.len(),
            intents.len()
        ));
    }

    let (lifecycle_events, lifecycle_update) = fixture.route_minted(window, &lifecycle);
    if lifecycle_update.is_some() {
        return Err("begin/preview unexpectedly dirtied the projection".into());
    }
    for minted in &lifecycle {
        let Some((ok, data)) = result_data(&lifecycle_events, minted.command_id.as_str()) else {
            return Err(format!("missing lifecycle receipt {}", minted.command_id));
        };
        if !ok || data.as_ref().and_then(|d| d.get("status")).is_some() {
            return Err(format!(
                "lifecycle receipt must be accepted without applied status: {data:?}"
            ));
        }
    }

    let commit = &commits[0];
    let (position_s, commit_target) = match &commit.intent {
        ruviform_ui::behavior::CommandIntent::Commit { value, target, .. } => {
            (value.plain, target.clone())
        }
        _ => unreachable!(),
    };
    if commit_target != al_gui::command::TIMELINE_SEEK_TARGET {
        return Err(format!("unexpected seek target {commit_target:?}"));
    }
    let position_before = fixture.session.timeline().seek_position_s();
    let viewport_before_s = fixture.session.timeline().viewport(fixture.duration_s);
    let width_before_s = viewport_before_s.end - viewport_before_s.start;
    if width_before_s >= fixture.duration_s {
        return Err(format!(
            "viewport delta oracle requires a narrow viewport before seek, got width {width_before_s} for duration {}",
            fixture.duration_s
        ));
    }
    let payload_before = timeline_payload(&fixture.screen())?;
    let (commit_events, update) = fixture.route_minted(window, &commits);
    let Some((ok, Some(receipt))) = result_data(&commit_events, commit.command_id.as_str()) else {
        return Err("missing commit result receipt".into());
    };
    if !ok
        || receipt.get("status").and_then(Value::as_str) != Some("applied")
        || receipt.get("position_s").and_then(Value::as_f64) != Some(position_s)
    {
        return Err(format!("unexpected commit receipt {receipt:?}"));
    }
    if fixture.session.timeline().seek_position_s() != position_s {
        return Err(format!(
            "navigation position {} != committed {position_s}",
            fixture.session.timeline().seek_position_s()
        ));
    }
    let changed = position_before != position_s;
    if changed != update.is_some() {
        return Err(format!(
            "seek projection dirty mismatch: position {position_before} -> {position_s}, update {}",
            update.is_some()
        ));
    }
    let mut viewport_delta = Value::Null;
    let validation = if let Some(spec) = update.as_ref() {
        let (valid, validation) = fixture.check_screen(spec);
        if !valid {
            return Err(format!("reprojected viewport mismatch: {validation}"));
        }
        let after = timeline_payload(spec)?;
        let waveform_changed = payload_before.waveform_viewport != after.waveform_viewport;
        let spectrogram_changed = payload_before.spectrogram_frames != after.spectrogram_frames;
        viewport_delta = json!({
            "waveform_before_s": payload_before.waveform_viewport.clone(),
            "waveform_after_s": after.waveform_viewport.clone(),
            "waveform_changed": waveform_changed,
            "spectrogram_frames_before": payload_before.spectrogram_frames.clone(),
            "spectrogram_frames_after": after.spectrogram_frames.clone(),
            "spectrogram_frames_changed": spectrogram_changed,
        });
        if !(waveform_changed && spectrogram_changed) {
            return Err(format!(
                "narrow-viewport seek did not prove a viewport payload delta: {viewport_delta}"
            ));
        }
        validation
    } else {
        Value::Null
    };

    let events: Vec<Event> = lifecycle_events.into_iter().chain(commit_events).collect();
    let reprojected = update.is_some();
    Ok(RoutedSeek {
        update,
        events,
        evidence: json!({
            "lifecycle_intents": lifecycle.len(),
            "lifecycle_update": false,
            "commit_receipt": receipt,
            "position_before_s": position_before,
            "seek_position_s": position_s,
            "reprojected": reprojected,
            "reprojection_ms": fixture.last_reprojection_ms,
            "projection": validation,
            "viewport_delta": viewport_delta,
        }),
    })
}

/// Commit receipt を scenario adapter の seek component へ返し、binding が
/// `Applied` へ到達したことを観察する。production composition では
/// `DesktopSession` がこの配送を行うが、test lane は adapter が所有する
/// view へ routing 結果を橋渡しする必要がある。
pub fn route_seek_intents_with_receipts(
    gui: &mut impl SemanticGuiTest,
    fixture: &mut ProductionTimeline,
    target: &ScenarioTarget,
    window: WindowId,
    intents: &[MintedIntent],
) -> Result<RoutedSeek, String> {
    let mut routed = route_seek_intents(fixture, window, intents)?;
    for event in &routed.events {
        gui.post_event(target, event)
            .map_err(|error| format!("failed to post routed seek receipt: {error}"))?;
    }
    gui.settle()
        .map_err(|error| format!("failed to settle routed seek receipts: {error}"))?;
    let snapshot = gui
        .observe(target, &ComponentKey::from(SEEK_KEY))
        .map_err(|error| format!("failed to observe seek binding after receipt post: {error}"))?;
    if snapshot.phase != CommandPhase::Applied {
        return Err(format!(
            "seek binding did not reach Applied after receipt post: {:?}",
            snapshot.phase
        ));
    }
    if let Some(object) = routed.evidence.as_object_mut() {
        object.insert(
            "receipt_post".to_string(),
            json!({
                "posted_events": routed.events.len(),
                "seek_binding_phase": format!("{:?}", snapshot.phase),
            }),
        );
    }
    Ok(routed)
}

/// Zoom action routing の oracle 結果。
pub struct RoutedZoom {
    /// width が実際に変わったときだけ Some。
    pub update: Option<ViewSpec>,
    /// 適用された zoom action。
    pub action: String,
    /// receipt の `applied` data。
    pub receipt: Value,
    /// report evidence へそのまま載せる JSON。
    pub evidence: Value,
}

/// adapter から得た zoom button intent を production session へ配送し、
/// receipt と再射影の有無を検査する。
pub fn route_zoom_intents(
    fixture: &mut ProductionTimeline,
    window: WindowId,
    intents: &[MintedIntent],
) -> Result<RoutedZoom, String> {
    if intents.len() != 1 {
        return Err(format!("expected one zoom intent, got {}", intents.len()));
    }
    let minted = &intents[0];
    let action = match &minted.intent {
        ruviform_ui::behavior::CommandIntent::Action {
            target,
            action,
            params,
            ..
        } if target == al_gui::command::TIMELINE_TARGET => {
            let duration = params
                .as_ref()
                .and_then(|p| p.get("duration_s"))
                .and_then(Value::as_f64);
            if duration != Some(fixture.duration_s) {
                return Err(format!(
                    "zoom duration param {duration:?} != {}",
                    fixture.duration_s
                ));
            }
            action.clone()
        }
        other => return Err(format!("expected al.timeline zoom action, got {other:?}")),
    };
    let width_before = fixture.session.timeline().zoom_width_s();
    let (events, update) = fixture.route_minted(window, intents);
    let Some((ok, Some(receipt))) = result_data(&events, minted.command_id.as_str()) else {
        return Err("missing zoom result receipt".into());
    };
    if !ok || receipt.get("status").and_then(Value::as_str) != Some("applied") {
        return Err(format!("unexpected zoom receipt {receipt:?}"));
    }
    let width_after = fixture.session.timeline().zoom_width_s();
    let changed = width_after != width_before;
    if changed != update.is_some() {
        return Err(format!(
            "projection dirty mismatch: width {width_before} -> {width_after}, update {}",
            update.is_some()
        ));
    }
    let validation = update.as_ref().map(|spec| {
        let (valid, validation) = fixture.check_screen(spec);
        json!({ "valid": valid, "detail": validation })
    });
    if validation
        .as_ref()
        .and_then(|v| v.get("valid"))
        .and_then(Value::as_bool)
        == Some(false)
    {
        return Err(format!("zoom projection mismatch: {validation:?}"));
    }
    let evidence = json!({
        "action": action,
        "receipt": receipt,
        "width_before_s": width_before,
        "width_after_s": width_after,
        "reprojected": update.is_some(),
        "reprojection_ms": fixture.last_reprojection_ms,
        "projection": validation,
    });
    Ok(RoutedZoom {
        update,
        action,
        receipt,
        evidence,
    })
}

/// session が配送した event 列から `command_id` の result を取り出す。
pub fn result_data(events: &[Event], command_id: &str) -> Option<(bool, Option<Value>)> {
    events.iter().find_map(|event| match event {
        Event::Result { id, ok, data, .. } if id.as_str() == command_id => {
            Some((*ok, data.clone()))
        }
        _ => None,
    })
}

/// production 実装とは別に、frame interval の交差を全 frame 走査で
/// 求める oracle。長尺 fixture でも frame 数は千の桁で、scenario の
/// 検査コストとして十分小さい。
fn brute_force_spectrum_frames(
    grid: &FrameGrid,
    sample_rate: u32,
    frames: u64,
    start_s: f64,
    end_s: f64,
) -> std::ops::Range<u64> {
    if frames == 0 {
        return 0..0;
    }
    let timebase = SampleTimebase::new(sample_rate).expect("fixture sample rate");
    let sample = |seconds: f64| {
        i128::from(i64::try_from(timebase.seconds_to_sample(seconds)).unwrap_or(i64::MAX))
    };
    let start = sample(start_s);
    let end = sample(end_s).max(start);
    if start == end {
        let at = grid
            .frame_at(start.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
            .clamp(0, i64::try_from(frames - 1).unwrap_or(i64::MAX)) as u64;
        return at..at.saturating_add(1).min(frames);
    }

    let mut first = None;
    let mut end_frame = 0;
    for frame in 0..frames {
        let frame_start = i128::from(grid.frame_start(frame));
        let frame_end = i128::from(grid.frame_end(frame));
        if frame_start < end && frame_end > start {
            first.get_or_insert(frame);
            end_frame = frame + 1;
        } else if first.is_some() && frame_start >= end {
            break;
        }
    }
    if let Some(start_frame) = first {
        return start_frame..end_frame;
    }

    let at = grid
        .frame_at(start.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64)
        .clamp(0, i64::try_from(frames - 1).unwrap_or(i64::MAX)) as u64;
    at..at.saturating_add(1).min(frames)
}

fn range_json(actual: &std::ops::Range<u64>, expected: &std::ops::Range<u64>) -> Value {
    json!({
        "actual": [actual.start, actual.end],
        "expected": [expected.start, expected.end],
    })
}

fn waveform_bins_bit_exact(actual: &[WaveformBin], expected: &[ruviform_viz::ViewBin]) -> bool {
    actual.len() == expected.len()
        && actual.iter().zip(expected).all(|(a, e)| {
            a.start == e.start
                && a.end == e.end
                && a.min.to_bits() == e.bucket.min.to_bits()
                && a.max.to_bits() == e.bucket.max.to_bits()
                && a.rms.to_bits() == e.bucket.rms.to_bits()
                && a.count == e.bucket.count
        })
}

/// desktop spec 内の timeline payload。
pub struct TimelinePayload {
    /// waveform の audio frame viewport。
    pub waveform_viewport: std::ops::Range<u64>,
    /// ruler の audio frame viewport。
    pub ruler_viewport: std::ops::Range<u64>,
    /// meter の audio frame viewport。
    pub meter_viewport: std::ops::Range<u64>,
    /// ruler tick 位置(audio frame)。
    pub ruler_ticks: Vec<f64>,
    /// waveform channel 0 の bins。
    pub waveform_bins: Vec<WaveformBin>,
    /// spectrogram の STFT frame viewport。
    pub spectrogram_frames: Option<std::ops::Range<u64>>,
    /// `(key, action)` の zoom button 一覧。
    pub zoom_buttons: Vec<(String, String)>,
}

/// spec から timeline 関連 payload を抽出する。adapter には mounted spec を
/// 読む API が無いため、update に投入する spec を独立に照合する。
pub fn timeline_payload(spec: &ViewSpec) -> Result<TimelinePayload, String> {
    #[derive(Default)]
    struct Found {
        waveform_viewport: Option<std::ops::Range<u64>>,
        ruler_viewport: Option<std::ops::Range<u64>>,
        meter_viewport: Option<std::ops::Range<u64>>,
        ruler_ticks: Vec<f64>,
        waveform_bins: Vec<WaveformBin>,
        spectrogram_frames: Option<std::ops::Range<u64>>,
        zoom_buttons: Vec<(String, String)>,
    }
    fn scan(node: &ComponentSpec, found: &mut Found) {
        match node {
            ComponentSpec::Panel(panel) => {
                for child in &panel.children {
                    scan(child, found);
                }
            }
            ComponentSpec::Tabs(tabs) => {
                for tab in &tabs.tabs {
                    scan(&tab.child, found);
                }
            }
            ComponentSpec::Waveform(waveform) if waveform.key.0 == WAVEFORM_KEY => {
                found.waveform_viewport = Some(waveform.viewport.clone());
                found.waveform_bins = waveform.channel_bins.first().cloned().unwrap_or_default();
            }
            ComponentSpec::TimeAxis(ruler) if ruler.key.0 == RULER_KEY => {
                found.ruler_viewport = Some(ruler.viewport.clone());
                found.ruler_ticks = ruler.ticks.iter().map(|tick| tick.at).collect();
            }
            ComponentSpec::Meter(meter) if meter.key.0 == METER_KEY => {
                found.meter_viewport = Some(meter.viewport.clone());
            }
            ComponentSpec::Spectrogram(spectrogram) if spectrogram.key.0 == SPECTROGRAM_KEY => {
                found.spectrogram_frames = Some(spectrogram.viewport.clone());
            }
            ComponentSpec::Button(button)
                if matches!(
                    button.key.0.as_str(),
                    ZOOM_IN_KEY | ZOOM_OUT_KEY | ZOOM_RESET_KEY
                ) =>
            {
                found
                    .zoom_buttons
                    .push((button.key.0.clone(), button.action.clone()));
            }
            _ => {}
        }
    }

    let mut found = Found::default();
    scan(&spec.root, &mut found);
    Ok(TimelinePayload {
        waveform_viewport: found.waveform_viewport.ok_or("waveform viewport missing")?,
        ruler_viewport: found.ruler_viewport.ok_or("ruler viewport missing")?,
        meter_viewport: found.meter_viewport.ok_or("meter viewport missing")?,
        ruler_ticks: found.ruler_ticks,
        waveform_bins: found.waveform_bins,
        spectrogram_frames: found.spectrogram_frames,
        zoom_buttons: found.zoom_buttons,
    })
}
