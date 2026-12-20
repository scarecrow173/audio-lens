//! timeline viewport と STFT frame の写像。

use std::ops::Range;

use ruviform_viz::{FrameGrid, SampleTimebase};

/// seconds viewport `[start_s, end_s)` がカバーする STFT frame 範囲。
///
/// frame interval `[frame_start, frame_end)` が seconds を sample へ写した
/// 区間と交差する frame を全て含め、`frames` へ clamp する。交差が空に
/// なる境界では空 tile を発明せず、viewport 開始位置を含む frame へ
/// 1 frame だけ寄せる。
#[must_use]
pub fn spectrum_frames_in_seconds(
    grid: &FrameGrid,
    timebase: &SampleTimebase,
    frames: u64,
    start_s: f64,
    end_s: f64,
) -> Range<u64> {
    if frames == 0 {
        return 0..0;
    }
    let start_sample = i128::from(timebase.seconds_to_sample(start_s));
    let end_sample = i128::from(timebase.seconds_to_sample(end_s)).max(start_sample);
    let first = i128::from(grid.first_start);
    let window = i128::from(grid.window);
    let hop = i128::from(grid.hop.max(1));
    let upper = i128::from(frames);

    if end_sample == start_sample {
        let at = clamped_frame_at(grid, start_sample, frames);
        return at..at.saturating_add(1).min(frames);
    }

    let start = (div_floor(start_sample - first - window, hop) + 1).clamp(0, upper);
    let end = div_ceil(end_sample - first, hop).clamp(0, upper);
    if end > start {
        return start as u64..end as u64;
    }

    let at = clamped_frame_at(grid, start_sample, frames);
    at..at.saturating_add(1).min(frames)
}

fn div_floor(value: i128, divisor: i128) -> i128 {
    value.div_euclid(divisor)
}

fn div_ceil(value: i128, divisor: i128) -> i128 {
    let q = value.div_euclid(divisor);
    if value.rem_euclid(divisor) == 0 {
        q
    } else {
        q + 1
    }
}

fn clamped_frame_at(grid: &FrameGrid, sample: i128, frames: u64) -> u64 {
    let sample = sample.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    grid.frame_at(sample).clamp(
        0,
        i64::try_from(frames.saturating_sub(1)).unwrap_or(i64::MAX),
    ) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> FrameGrid {
        FrameGrid::new(2048, 1024, 0).expect("grid")
    }

    fn timebase() -> SampleTimebase {
        SampleTimebase::new(48_000).expect("test sample rate is nonzero")
    }

    #[test]
    fn includes_frames_intersecting_the_sample_interval() {
        assert_eq!(
            spectrum_frames_in_seconds(&grid(), &timebase(), 2000, 10.0, 20.0),
            467..938
        );
    }

    #[test]
    fn honors_negative_first_start() {
        let grid = FrameGrid::new(2048, 1024, -1024).expect("grid");
        assert_eq!(
            spectrum_frames_in_seconds(&grid, &timebase(), 2000, 0.0, 1.0),
            0..48
        );
    }

    #[test]
    fn empty_intersection_falls_back_to_one_frame() {
        assert_eq!(
            spectrum_frames_in_seconds(&grid(), &timebase(), 2000, 1.0, 1.0),
            46..47
        );
    }

    #[test]
    fn clamps_to_the_frame_count() {
        assert_eq!(
            spectrum_frames_in_seconds(&grid(), &timebase(), 10, 9.0, 20.0),
            9..10
        );
    }
}
