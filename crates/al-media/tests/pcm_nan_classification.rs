//! 公開 PCM 数値経路を整数ワイヤ語と独立した期待値で検査する。

use std::io::Cursor;

use al_media::wav::{WavEncoding, WavWriter, read_wav_range};
use al_media::{
    DecodedAudio, SampleFormat, VideoFeatureConfig, decode_avi, decode_mp4, decode_wav,
};
use al_testkit::media::{AviSpec, AviStreamSpec, MoviPacket, write_avi};
use al_testkit::mp4::{Mp4EntrySpec, Mp4Spec, Mp4TableSpec, Mp4TrackSpec, mp4_language, write_mp4};

const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
const FRAME_BYTES: usize = 8;

// 非 NaN は IEEE 754 の両精度での表現を明示する。
// NaN の両列は独立に選んだ入力語であり、変換後の表現は分類だけを比較する。
const SAMPLES: [(u32, u64); 20] = [
    (0x7f80_0001, 0x7ff0_0000_0000_0001), // +sNaN
    (0x8000_0000, 0x8000_0000_0000_0000), // -0
    (0xffc0_0123, 0xfff8_0000_0000_0123), // -qNaN
    (0x0000_0001, 0x36a0_0000_0000_0000), // +min subnormal
    (0x7fc0_0000, 0x7ff8_0000_0000_0000), // +qNaN
    (0xff80_0000, 0xfff0_0000_0000_0000), // -infinity
    (0x3fc0_0000, 0x3ff8_0000_0000_0000), // +1.5
    (0xffbf_ffff, 0xfff7_ffff_ffff_ffff), // -sNaN
    (0x0000_0000, 0x0000_0000_0000_0000), // +0
    (0x7f80_1234, 0x7ff0_0000_0000_1234), // +sNaN
    (0x7f7f_ffff, 0x47ef_ffff_e000_0000), // +max finite
    (0xff80_0001, 0xfff0_0000_0000_0001), // -sNaN
    (0x7fff_ffff, 0x7fff_ffff_ffff_ffff), // +qNaN
    (0x8080_0000, 0xb810_0000_0000_0000), // -min normal
    (0xffc0_0000, 0xfff8_0000_0000_0000), // -qNaN
    (0x7f80_0000, 0x7ff0_0000_0000_0000), // +infinity
    (0x8000_0001, 0xb6a0_0000_0000_0000), // -min subnormal
    (0xc020_0000, 0xc004_0000_0000_0000), // -2.5
    (0x0080_0000, 0x3810_0000_0000_0000), // +min normal
    (0xff7f_ffff, 0xc7ef_ffff_e000_0000), // -max finite
];

fn nan32(bits: u32) -> bool {
    bits & 0x7f80_0000 == 0x7f80_0000 && bits & 0x007f_ffff != 0
}

fn nan64(bits: u64) -> bool {
    bits & 0x7ff0_0000_0000_0000 == 0x7ff0_0000_0000_0000 && bits & 0x000f_ffff_ffff_ffff != 0
}

fn wire_bytes(big_endian: bool) -> Vec<u8> {
    SAMPLES
        .iter()
        .flat_map(|&(bits, _)| {
            if big_endian {
                bits.to_be_bytes()
            } else {
                bits.to_le_bytes()
            }
        })
        .collect()
}

fn assert_decoded(audio: &DecodedAudio, expected: &[(u32, u64)]) {
    assert_eq!(audio.channels, CHANNELS);
    assert_eq!(audio.sample_rate, RATE);
    assert_eq!(audio.bits_per_sample, 32);
    assert_eq!(audio.sample_format, SampleFormat::Float32);
    assert_eq!(
        audio.frames() as usize,
        expected.len() / usize::from(CHANNELS)
    );
    assert_eq!(audio.samples.len(), expected.len());
    for (index, (&sample, &(wire, widened))) in audio.samples.iter().zip(expected).enumerate() {
        let actual = sample.to_bits();
        if nan32(wire) {
            assert!(
                nan64(actual),
                "sample {index}: {wire:08x} widened to {actual:016x}"
            );
        } else {
            assert_eq!(actual, widened, "sample {index}: non-NaN Float32 widening");
        }
    }
}

fn float_format() -> Vec<u8> {
    let block_align = FRAME_BYTES as u16;
    [
        &3u16.to_le_bytes()[..],
        &CHANNELS.to_le_bytes(),
        &RATE.to_le_bytes(),
        &(RATE * u32::from(block_align)).to_le_bytes(),
        &block_align.to_le_bytes(),
        &32u16.to_le_bytes(),
    ]
    .concat()
}

#[test]
fn wav_public_readers_and_writer_preserve_float32_classification() {
    let wire = wire_bytes(false);
    let wav = [
        &b"RIFF"[..],
        &(36 + wire.len() as u32).to_le_bytes(),
        b"WAVEfmt ",
        &16u32.to_le_bytes(),
        &float_format(),
        b"data",
        &(wire.len() as u32).to_le_bytes(),
        &wire,
    ]
    .concat();
    assert_decoded(&decode_wav(&wav).unwrap(), &SAMPLES);
    // 先頭と末尾を除いた範囲で別の seek/read 経路を通す。
    let mut reader = Cursor::new(&wav);
    let end = SAMPLES.len() / usize::from(CHANNELS) - 1;
    assert_decoded(
        &read_wav_range(&mut reader, 1, end as u64).unwrap(),
        &SAMPLES[2..end * usize::from(CHANNELS)],
    );

    // f64 専用の入力で underflow、ties-to-even、overflow も検査する。
    let narrowing_only = [
        (0x8000_0000, 0x8000_0000_0000_0001, 0x8000_0000_0000_0000),
        (0x0000_0000, 0x3690_0000_0000_0000, 0x0000_0000_0000_0000), // 2^-150
        (0x3f80_0000, 0x3ff0_0000_1000_0000, 0x3ff0_0000_0000_0000), // 1 + 2^-24
        (0x3f80_0002, 0x3ff0_0000_3000_0000, 0x3ff0_0000_4000_0000), // 1 + 3 * 2^-24
        (0x7f80_0000, 0x7fef_ffff_ffff_ffff, 0x7ff0_0000_0000_0000),
        (0xff80_0000, 0xffef_ffff_ffff_ffff, 0xfff0_0000_0000_0000),
    ];
    let cases: Vec<_> = SAMPLES
        .into_iter()
        .map(|(wire, wide)| (wire, wide, wide))
        .chain(narrowing_only)
        .collect();
    let inputs: Vec<_> = cases
        .iter()
        .map(|&(_, bits, _)| f64::from_bits(bits))
        .collect();
    let mut writer = WavWriter::new(
        Cursor::new(Vec::new()),
        WavEncoding::Float32,
        CHANNELS,
        RATE,
    )
    .unwrap();
    writer.write_samples(&inputs).unwrap();
    let written = writer.finish().unwrap().into_inner();
    // Reader と独立に writer の出力語を観測する。
    assert_eq!(&written[36..40], b"data");
    let payload = &written[44..];
    assert_eq!(payload.len(), cases.len() * 4);
    for (index, (&bytes, &(narrowed, input, _))) in
        payload.as_chunks::<4>().0.iter().zip(&cases).enumerate()
    {
        let actual = u32::from_le_bytes(bytes);
        if nan64(input) {
            assert!(
                nan32(actual),
                "sample {index}: {input:016x} narrowed to {actual:08x}"
            );
        } else {
            assert_eq!(
                actual, narrowed,
                "sample {index}: non-NaN Float32 narrowing"
            );
        }
    }
    let roundtrip: Vec<_> = cases
        .into_iter()
        .map(|(wire, _, wide)| (wire, wide))
        .collect();
    assert_decoded(&decode_wav(&written).unwrap(), &roundtrip);
}

#[test]
fn mp4_public_decoder_preserves_float32_classification_in_both_endiannesses() {
    for big_endian in [false, true] {
        let wire = wire_bytes(big_endian);
        let frames = (wire.len() / FRAME_BYTES) as u32;
        let track = Mp4TrackSpec {
            track_id: 1,
            handler: *b"soun",
            timescale: RATE,
            duration: u64::from(frames),
            language: mp4_language(b"und"),
            entry: Mp4EntrySpec::Sound {
                codec: *b"fpcm",
                channels: CHANNELS,
                bits: 32,
                rate: RATE,
                version: 0,
                lpcm_flags: 0,
                pcmc: Some((u8::from(!big_endian), 32)),
            },
            table: Mp4TableSpec {
                stsc: vec![(1, 1, 1)],
                chunks: wire
                    .as_chunks::<FRAME_BYTES>()
                    .0
                    .iter()
                    .map(|frame| frame.to_vec())
                    .collect(),
                ..Mp4TableSpec::uniform(Vec::new(), frames, FRAME_BYTES as u32, 1)
            },
            extra_trak_boxes: Vec::new(),
        };
        let spec = Mp4Spec {
            major_brand: *b"isom",
            compatible_brands: vec![*b"isom"],
            movie_timescale: RATE,
            tracks: vec![track],
            extra_top_boxes: Vec::new(),
        };
        let media = decode_mp4(&write_mp4(&spec)).unwrap();
        assert!(media.integrity.is_empty(), "{:?}", media.integrity);
        assert_decoded(&media.audio.expect("fpcm decoded"), &SAMPLES);
    }
}

#[test]
fn avi_public_decoder_preserves_float32_classification_across_wb_packets() {
    let wire = wire_bytes(false);
    let block_align = FRAME_BYTES as u32;
    let mut audio = AviStreamSpec::pcm_audio(CHANNELS, RATE);
    audio.scale = block_align;
    audio.rate = RATE * block_align;
    audio.sample_size = block_align;
    audio.format = float_format();
    audio.format.extend_from_slice(&0u16.to_le_bytes()); // WAVEFORMATEX cbSize
    let spec = AviSpec {
        width: 4,
        height: 2,
        usec_per_frame: 33_333,
        total_frames: None,
        streams: vec![audio],
        packets: vec![
            MoviPacket::audio(0, wire[..FRAME_BYTES * 3].to_vec()),
            MoviPacket::audio(0, wire[FRAME_BYTES * 3..].to_vec()),
        ],
    };
    let media = decode_avi(&write_avi(&spec), &VideoFeatureConfig::default()).unwrap();
    assert_decoded(&media.audio.expect("WAVEFORMATEX decoded"), &SAMPLES);
}
