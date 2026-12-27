//! Fake 層・GPUI 層で共有する Source fixture(AL-G3)と Job fixture(AL-G4)。
#![allow(dead_code)]

#[cfg(feature = "gpui-test")]
pub mod gpui_theme;
pub mod production;
pub mod scenario;
pub mod scenario_catalog;
pub mod theme_source;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use al_core::{JobId, StageKind, StageStatus};
use al_gui::view::source::WaveformView;
use al_service::jobs::{JobService, RunControl, RunSpec};
use al_service::parse_input_spec;
use al_testkit::media::wav_s16_bytes;
use ruviform_viz::{SliceWaveform, WaveformSource};
use serde_json::json;

// 実 Window の job create と同じ停止監視。完了は Tick 後の runtime で判定する。
pub const JOB_DRAIN_WATCHDOG: Duration = Duration::from_secs(15);

pub fn drive_job_ticks(idle_after_tick: impl FnMut() -> bool) {
    let start = Instant::now();
    let idle = pump_job_ticks(idle_after_tick, || start.elapsed(), std::thread::sleep);
    assert!(
        idle,
        "worker still running after {:?}; no terminal job signal was drained",
        start.elapsed()
    );
}

pub fn pump_job_ticks(
    mut idle_after_tick: impl FnMut() -> bool,
    elapsed: impl Fn() -> Duration,
    mut wait: impl FnMut(Duration),
) -> bool {
    // 最後の wait 中に届いた signal も、期限を判定する前に drain する。
    while !idle_after_tick() {
        let remaining = JOB_DRAIN_WATCHDOG.saturating_sub(elapsed());
        if remaining.is_zero() {
            return false;
        }
        wait(remaining.min(Duration::from_millis(2)));
    }
    true
}

/// `ingest → cheap_analysis → dataset` の job 段数。
pub const JOB_STAGES: usize = 3;

/// 1 秒の capture `wav` から `base` 配下に完了済みの job を作る。
pub fn make_job(base: &Path, wav: &Path) -> JobId {
    make_job_seconds(base, wav, 1)
}

/// `seconds` 秒の capture `wav` から `base` 配下に完了済みの job を作る。
pub fn make_job_seconds(base: &Path, wav: &Path, seconds: usize) -> JobId {
    let frames = 48_000 * seconds;
    let samples: Vec<i16> = (0..frames).map(|i| (i % 400) as i16 - 200).collect();
    std::fs::write(wav, wav_s16_bytes(1, 48_000, &samples)).unwrap();
    let spec = RunSpec {
        inputs: vec![parse_input_spec(&format!("capture_bug:{}", wav.display())).unwrap()],
        stages: Some(vec![
            StageKind::Ingest,
            StageKind::CheapAnalysis,
            StageKind::Dataset,
        ]),
        config: json!({}),
    };
    let (job_id, manifest) = JobService::new(base)
        .run(spec, &RunControl::default())
        .unwrap();
    assert_eq!(manifest.stages.len(), JOB_STAGES);
    assert!(
        manifest
            .stages
            .iter()
            .all(|s| s.status == StageStatus::Completed)
    );
    job_id
}

pub const SAMPLE_RATE: u32 = 48_000;
/// 0.1 秒。`[1200, 1440)` frame を NaN gap にする。
pub const FRAMES: usize = 4_800;
pub const GAP: std::ops::Range<usize> = 1_200..1_440;

pub fn fixture_view() -> WaveformView {
    let samples: Vec<f64> = (0..FRAMES)
        .map(|i| {
            if GAP.contains(&i) {
                f64::NAN
            } else {
                (i as f64 * 0.01).sin() * 0.75
            }
        })
        .collect();
    let source: Arc<dyn WaveformSource> =
        Arc::new(SliceWaveform::new(SAMPLE_RATE, 1, samples).expect("slice waveform"));
    WaveformView::try_from_source(source).expect("waveform view")
}
