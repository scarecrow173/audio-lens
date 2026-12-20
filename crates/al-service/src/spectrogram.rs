//! Spectrogram tile の bounded read 契約。
//!
//! 実装の分割・集計は ruviform `Spectrogram::tile_bounded` に委ね、
//! AudioLens は service/native view が共有する read budget だけを定義する。

use ruviform_viz::{Result, Spectrogram, Tile, TileRequest};

/// 1 回の storage read がカバーする frame/bin cell 数の上限。
/// complex tensor では re/im がそれぞれこの要素数までになり、
/// 1 read あたり約 1 MiB の f64 payload に抑えられる。
pub const SPECTROGRAM_TILE_MAX_READ_CELLS: usize = 1 << 16;

/// `req` と同じ出力 cell を bounded read で組み立てる。
///
/// # Errors
/// `req` が不正、または source の読み出しに失敗した場合。
pub fn tile_spectrogram_bounded(spectrogram: &Spectrogram, req: &TileRequest) -> Result<Tile> {
    spectrogram.tile_bounded(req, SPECTROGRAM_TILE_MAX_READ_CELLS, None)
}

#[cfg(test)]
mod tests {
    use std::ops::Range;
    use std::sync::{Arc, Mutex};

    use ruviform_viz::source::{SpectrumData, SpectrumSource, SpectrumTile, VecSpectrum};
    use ruviform_viz::{Aggregate, BinAxis, FrameGrid, RowSpec, SpectrumInfo};

    use super::*;

    fn spectrum(frames: u64, bins: usize) -> (SpectrumInfo, VecSpectrum) {
        let info = SpectrumInfo {
            frames,
            bins,
            grid: FrameGrid::new(8, 4, 0).expect("grid"),
            axis: BinAxis::Uniform {
                first_hz: 0.0,
                step_hz: 1.0,
            },
            sample_rate: 48_000,
        };
        let len = usize::try_from(frames).expect("small test frame count") * bins;
        let data = SpectrumData::Complex {
            re: (0..len).map(|i| (i % 17) as f64).collect(),
            im: (0..len).map(|i| (i % 7) as f64).collect(),
        };
        let vec = VecSpectrum::new(info.clone(), data).expect("spectrum");
        (info, vec)
    }

    fn assert_same_tile_bits(left: &Tile, right: &Tile) {
        assert_eq!(left.frames, right.frames);
        assert_eq!(left.cols, right.cols);
        assert_eq!(left.rows, right.rows);
        assert_eq!(left.values.len(), right.values.len());
        for (i, (&a, &b)) in left.values.iter().zip(&right.values).enumerate() {
            assert!(
                (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits(),
                "value {i}: {a} != {b}"
            );
        }
    }

    #[test]
    fn bounded_tile_matches_one_shot_at_column_and_range_edges() {
        let (_info, vec) = spectrum(37, 5);
        let spectrogram = Spectrogram::new(Arc::new(vec));
        for frames in [0..0, 3..31, 7..8, 0..37] {
            for cols in [1, 2, 5, 17, 37] {
                let req = TileRequest {
                    frames: frames.clone(),
                    rows: RowSpec::uniform(5, 4),
                    cols,
                    aggregate: Aggregate::Max,
                };
                assert_same_tile_bits(
                    &tile_spectrogram_bounded(&spectrogram, &req).expect("bounded"),
                    &spectrogram.tile(&req).expect("one-shot"),
                );
            }
        }
    }

    struct ReadLogSpectrum {
        inner: VecSpectrum,
        sizes: Mutex<Vec<usize>>,
    }

    impl ReadLogSpectrum {
        fn take_sizes(&self) -> Vec<usize> {
            std::mem::take(&mut *self.sizes.lock().expect("read log"))
        }
    }

    impl SpectrumSource for ReadLogSpectrum {
        fn info(&self) -> SpectrumInfo {
            self.inner.info()
        }

        fn read_tile(&self, frames: Range<u64>, bins: Range<usize>) -> Result<SpectrumTile> {
            let cells =
                usize::try_from(frames.end - frames.start).expect("small test read") * bins.len();
            self.sizes.lock().expect("read log").push(cells);
            self.inner.read_tile(frames, bins)
        }
    }

    #[test]
    fn storage_reads_stay_within_the_shared_cell_budget() {
        let (_info, vec) = spectrum(70_000, 4);
        let source = Arc::new(ReadLogSpectrum {
            inner: vec,
            sizes: Mutex::new(Vec::new()),
        });
        let spectrogram = Spectrogram::new(source.clone());
        let req = TileRequest {
            frames: 0..70_000,
            rows: RowSpec::uniform(4, 4),
            cols: 64,
            aggregate: Aggregate::Max,
        };
        let one_shot = spectrogram.tile(&req).expect("one-shot");
        source.take_sizes();

        let bounded = tile_spectrogram_bounded(&spectrogram, &req).expect("bounded");

        let sizes = source.take_sizes();
        assert!(sizes.len() > 1, "reads must be split: {sizes:?}");
        assert!(
            sizes
                .iter()
                .all(|&size| size <= SPECTROGRAM_TILE_MAX_READ_CELLS),
            "read sizes exceed budget: {sizes:?}"
        );
        assert_same_tile_bits(&bounded, &one_shot);
    }
}
