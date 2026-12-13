//! timeline navigation state と viewport 導出。

use std::ops::Range;

/// 長尺 source の初期 viewport 幅(秒)。
pub const DEFAULT_ZOOM_WIDTH_S: f64 = 10.0;
/// zoom width の下限(秒)。source が短い場合は duration が下限になる。
pub const MIN_ZOOM_WIDTH_S: f64 = 0.001;
/// zoom-in の倍率。
pub const ZOOM_IN_FACTOR: f64 = 0.5;
/// zoom-out の倍率。
pub const ZOOM_OUT_FACTOR: f64 = 2.0;

/// Commit 済み seek 位置と希望 zoom width だけを持つ navigation state。
/// viewport start/end はこれらと duration から導出し、独立した truth を
/// 持たない。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineNavigation {
    seek_position_s: f64,
    zoom_width_s: f64,
}

impl Default for TimelineNavigation {
    fn default() -> Self {
        Self {
            seek_position_s: 0.0,
            zoom_width_s: DEFAULT_ZOOM_WIDTH_S,
        }
    }
}

impl TimelineNavigation {
    /// Commit 済み seek 位置(秒)。
    #[must_use]
    pub fn seek_position_s(&self) -> f64 {
        self.seek_position_s
    }

    /// 希望 zoom width(秒)。duration による clamp は viewport 導出時に行う。
    #[must_use]
    pub fn zoom_width_s(&self) -> f64 {
        self.zoom_width_s
    }

    /// `duration_s` に対する実効 viewport。seek 位置を中心に置き、
    /// 両端を source 境界へ clamp する。
    #[must_use]
    pub fn viewport(&self, duration_s: f64) -> Range<f64> {
        if !valid_duration(duration_s) {
            return 0.0..0.0;
        }
        let width = self.effective_width(duration_s);
        let center = self.seek_position_s.clamp(0.0, duration_s);
        let max_start = (duration_s - width).max(0.0);
        let start = (center - width * 0.5).clamp(0.0, max_start);
        start..start + width
    }

    /// Commit された位置を採用する。負・非有限値は採用せず、実際に
    /// 変わったときだけ `true` を返す。
    pub fn seek(&mut self, position_s: f64) -> bool {
        if !position_s.is_finite() || position_s < 0.0 {
            return false;
        }
        let changed = self.seek_position_s != position_s;
        self.seek_position_s = position_s;
        changed
    }

    /// zoom-in を適用する。現在の実効 width から倍率を掛けるため、
    /// 短い source で初期値 10 秒が残っていても 1 回目から表示へ効く。
    pub fn zoom_in(&mut self, duration_s: f64) -> bool {
        self.zoom(duration_s, ZOOM_IN_FACTOR)
    }

    /// zoom-out を適用し、duration を上限として clamp する。
    pub fn zoom_out(&mut self, duration_s: f64) -> bool {
        self.zoom(duration_s, ZOOM_OUT_FACTOR)
    }

    /// 初期規則 `min(10s, duration)` へ戻す。
    pub fn zoom_reset(&mut self, duration_s: f64) -> bool {
        if !valid_duration(duration_s) {
            return false;
        }
        self.set_width(DEFAULT_ZOOM_WIDTH_S.min(duration_s))
    }

    fn zoom(&mut self, duration_s: f64, factor: f64) -> bool {
        if !valid_duration(duration_s) {
            return false;
        }
        let width = self.effective_width(duration_s) * factor;
        let width = width.clamp(MIN_ZOOM_WIDTH_S.min(duration_s), duration_s);
        self.set_width(width)
    }

    fn set_width(&mut self, width: f64) -> bool {
        let changed = self.zoom_width_s != width;
        self.zoom_width_s = width;
        changed
    }

    fn effective_width(&self, duration_s: f64) -> f64 {
        self.zoom_width_s
            .clamp(MIN_ZOOM_WIDTH_S.min(duration_s), duration_s)
    }
}

fn valid_duration(duration_s: f64) -> bool {
    duration_s.is_finite() && duration_s > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_viewport_is_bounded_for_a_long_source() {
        let nav = TimelineNavigation::default();
        assert_eq!(nav.viewport(30.0), 0.0..10.0);
    }

    #[test]
    fn initial_viewport_covers_a_short_source() {
        let nav = TimelineNavigation::default();
        assert_eq!(nav.viewport(1.0), 0.0..1.0);
    }

    #[test]
    fn seek_centers_the_viewport() {
        let mut nav = TimelineNavigation::default();
        assert!(nav.seek(15.0));
        assert_eq!(nav.viewport(30.0), 10.0..20.0);
    }

    #[test]
    fn seek_clamps_the_centered_viewport_at_both_edges() {
        let mut nav = TimelineNavigation::default();
        nav.seek(29.0);
        assert_eq!(nav.viewport(30.0), 20.0..30.0);
        nav.seek(1.0);
        assert_eq!(nav.viewport(30.0), 0.0..10.0);
    }

    #[test]
    fn zoom_uses_the_effective_width_and_clamps_to_duration() {
        let mut nav = TimelineNavigation::default();
        assert!(nav.zoom_in(1.0));
        assert_eq!(nav.zoom_width_s(), 0.5);
        assert!(nav.zoom_out(1.0));
        assert_eq!(nav.zoom_width_s(), 1.0);
        assert!(!nav.zoom_out(1.0));
    }

    #[test]
    fn zoom_reset_restores_the_initial_width_rule() {
        let mut nav = TimelineNavigation::default();
        nav.zoom_in(30.0);
        assert!(nav.zoom_reset(30.0));
        assert_eq!(nav.zoom_width_s(), 10.0);
        assert!(nav.zoom_reset(1.0));
        assert_eq!(nav.zoom_width_s(), 1.0);
    }
}
