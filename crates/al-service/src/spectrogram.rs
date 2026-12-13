//! Spectrogram tile の bounded read 契約。
//!
//! ruviform `Spectrogram::tile` は出力 cell を viewport 比例へ抑える一方、
//! 集計前に要求 frame span 全体を一度に読む。AudioLens は長尺 dataset の
//! intermediate tensor を直接 view へ供給するため、service/native view の
//! 両方で出力 column chunk ごとの read に分割し、peak memory を viewport
//! 全体ではなく chunk 比例へ抑える。

use std::ops::Range;
use std::sync::Arc;

use ruviform_viz::source::VecSpectrum;
use ruviform_viz::{Result, Spectrogram, Tile, TileRequest, VizError};

/// 1 回の storage read がカバーする output column 数。読み出し領域は
/// viewport 比例のままだが、chunked tensor の物理 chunk 再読を避ける。
const TILE_READ_CHUNK_COLS: usize = 32;

/// `req` と同じ出力 cell を bounded な column chunk read で組み立てる。
///
/// 1 output column ずつ storage read すると chunked tensor の同じ物理
/// chunk を数百回読み直すため、`TILE_READ_CHUNK_COLS` 分の出力列が
/// カバーする frame 範囲を 1 回だけ読み、列ごとの集計は ruviform
/// `Spectrogram::tile`(cols=1)へ委ねる。column 分割は ruviform
/// `Tile::columns` と同じ規則で、one-shot tile と値が一致する。
///
/// # Errors
/// `req` が不正、または source の読み出しに失敗した場合。
pub fn tile_spectrogram_by_columns(spectrogram: &Spectrogram, req: &TileRequest) -> Result<Tile> {
    if req.cols == 0 {
        return Err(VizError::Invalid("cols"));
    }
    let rows = req.rows.rows();
    if rows == 0 {
        return Err(VizError::Invalid("rows"));
    }
    let info = spectrogram.info();
    let f0 = req.frames.start.min(info.frames);
    let f1 = req.frames.end.min(info.frames).max(f0);
    let span = (f1 - f0).max(1);
    let covered = req.rows.covered();
    let b0 = covered.start.min(info.bins);
    let b1 = covered.end.min(info.bins).max(b0);
    let mut values = vec![f64::NAN; rows * req.cols];
    if f0 == f1 || b0 == b1 {
        return Ok(Tile {
            frames: f0..f1,
            cols: req.cols,
            rows,
            values,
        });
    }

    let source = spectrogram.source();
    for c0 in (0..req.cols).step_by(TILE_READ_CHUNK_COLS) {
        let cend = (c0 + TILE_READ_CHUNK_COLS).min(req.cols);
        let first = column_offsets(span, req.cols, c0);
        let last = column_offsets(span, req.cols, cend - 1);
        let read_frames = (f0 + first.start).min(f1)..(f0 + last.end).min(f1);
        if read_frames.start >= read_frames.end {
            continue;
        }
        let read = source.read_tile(read_frames, b0..b1)?;
        if read.frames == 0 || read.bins == 0 {
            continue;
        }
        let frame_start = read.frame_start;
        let bin_start = read.bin_start;
        let mut chunk_info = info.clone();
        chunk_info.frames = read.frames as u64;
        chunk_info.bins = read.bins;
        let chunked = VecSpectrum::new(chunk_info, read.data)?;
        let chunked = Spectrogram::new(Arc::new(chunked));

        let mut local_rows = req.rows.clone();
        for bins in &mut local_rows.bins {
            bins.start = bins.start.saturating_sub(bin_start);
            bins.end = bins.end.saturating_sub(bin_start);
        }
        for c in c0..cend {
            let offsets = column_offsets(span, req.cols, c);
            let af0 = (f0 + offsets.start).min(f1);
            let af1 = (f0 + offsets.end).min(f1);
            let mut column_req = req.clone();
            column_req.frames = af0.saturating_sub(frame_start)..af1.saturating_sub(frame_start);
            column_req.rows = local_rows.clone();
            column_req.cols = 1;
            let column = chunked.tile(&column_req)?;
            for r in 0..rows {
                values[r * req.cols + c] = column.values[r];
            }
        }
    }
    Ok(Tile {
        frames: f0..f1,
        cols: req.cols,
        rows,
        values,
    })
}

/// ruviform `Spectrogram::tile` の time column 分割規則。
fn column_offsets(span: u64, cols: usize, c: usize) -> Range<u64> {
    let (c, cols) = (c as u64, cols as u64);
    let cf0 = span * c / cols;
    let cf1 = (span * (c + 1) / cols).max(cf0 + 1);
    cf0..cf1
}

#[cfg(test)]
mod tests {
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
        let data =
            SpectrumData::Magnitude((0..frames * bins as u64).map(|i| (i % 17) as f64).collect());
        let vec = VecSpectrum::new(info.clone(), data).expect("spectrum");
        (info, vec)
    }

    #[test]
    fn column_chunked_tile_matches_one_shot_tile() {
        let (_info, vec) = spectrum(37, 5);
        let spectrogram = Spectrogram::new(Arc::new(vec));
        for (cols, aggregate) in [
            (11, Aggregate::Max),
            // 32 column の read chunk 境界を跨ぐ分割でも one-shot と一致する。
            (37, Aggregate::Max),
            (37, Aggregate::Mean),
        ] {
            let req = TileRequest {
                frames: 3..31,
                rows: RowSpec::uniform(5, 4),
                cols,
                aggregate,
            };
            assert_eq!(
                tile_spectrogram_by_columns(&spectrogram, &req).expect("chunked"),
                spectrogram.tile(&req).expect("one-shot"),
                "cols={cols} aggregate={aggregate:?}"
            );
        }
    }

    struct ReadLogSpectrum {
        inner: VecSpectrum,
        frame_lens: Mutex<Vec<u64>>,
    }

    impl SpectrumSource for ReadLogSpectrum {
        fn info(&self) -> SpectrumInfo {
            self.inner.info()
        }

        fn read_tile(&self, frames: Range<u64>, bins: Range<usize>) -> Result<SpectrumTile> {
            self.frame_lens
                .lock()
                .expect("frame log")
                .push(frames.end - frames.start);
            self.inner.read_tile(frames, bins)
        }
    }

    #[test]
    fn column_chunks_bound_each_storage_read_below_the_viewport_span() {
        let (_info, vec) = spectrum(1_024, 4);
        let source = Arc::new(ReadLogSpectrum {
            inner: vec,
            frame_lens: Mutex::new(Vec::new()),
        });
        let spectrogram = Spectrogram::new(source.clone());
        let req = TileRequest {
            frames: 0..1_000,
            rows: RowSpec::uniform(4, 4),
            cols: 64,
            aggregate: Aggregate::Max,
        };

        tile_spectrogram_by_columns(&spectrogram, &req).expect("chunked");

        let lens = source.frame_lens.lock().expect("frame log");
        assert!(lens.len() > 1, "reads must be chunked: {lens:?}");
        assert!(
            lens.iter().all(|len| *len < 1_000),
            "each read must stay below the full viewport span: {lens:?}"
        );
    }
}
