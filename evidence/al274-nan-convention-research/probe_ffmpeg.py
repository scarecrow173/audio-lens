"""Inspect WAV sample words from an installed FFmpeg, without decoding in Python."""

import struct
import subprocess


def riff_chunk(tag, data):
    return struct.pack("<4sI", tag, len(data)) + data + bytes(len(data) % 2)


def float32_wav(words):
    fmt = struct.pack("<HHIIHHH", 3, 1, 48000, 192000, 4, 32, 0)
    body = b"WAVE" + riff_chunk(b"fmt ", fmt)
    body += riff_chunk(b"fact", struct.pack("<I", len(words)))
    body += riff_chunk(b"data", struct.pack(f"<{len(words)}I", *words))
    return riff_chunk(b"RIFF", body)


def sample_words(wav, width, count):
    assert wav[:4] == b"RIFF" and wav[8:12] == b"WAVE"
    fmt = None
    offset = 12
    while offset + 8 <= len(wav):
        tag, size = struct.unpack_from("<4sI", wav, offset)
        start = offset + 8
        if tag == b"fmt ":
            fmt = wav[start:start + size]
        if tag == b"data":
            # FFmpeg uses the unknown length marker on a non-seekable output.
            assert fmt is not None
            encoding, channels, rate, _, alignment, bits = struct.unpack_from("<HHIIHH", fmt)
            if encoding == 0xFFFE:
                (encoding,) = struct.unpack_from("<I", fmt, 24)
            assert (encoding, channels, rate, alignment, bits) == (3, 1, 48000, width, 8 * width)
            data = wav[start:] if size == 0xFFFFFFFF else wav[start:start + size]
            assert len(data) == width * count
            return struct.unpack("<" + ("I" if width == 4 else "Q") * count, data)
        offset = start + size + size % 2
    raise ValueError("WAV data chunk not found")


def ffmpeg(*args, data=None):
    command = ["mise", "exec", "--", "ffmpeg", *args]
    result = subprocess.run(command, input=data, capture_output=True, check=True, timeout=30)
    print(f"{subprocess.list2cmdline(command)} (exit {result.returncode})")
    return result.stdout


def transcode(wav, codec, *options):
    return ffmpeg("-hide_banner", "-loglevel", "error", "-f", "wav", "-i", "pipe:0",
                  "-map", "0:a:0", *options, "-c:a", codec, "-f", "wav", "pipe:1", data=wav)


def show(label, words, width):
    print(f"{label}: " + " ".join(f"{word:0{width * 2}x}" for word in words))


def main():
    words = (0x7F800001, 0xFF812345, 0x7FC12345, 0xFFC54321, 0x80000000, 0x3F000000)
    source = float32_wav(words)
    print(ffmpeg("-version").decode().splitlines()[0])
    show("input f32", sample_words(source, 4, len(words)), 4)
    show("stream copy f32", sample_words(transcode(source, "copy"), 4, len(words)), 4)
    show("same-codec f32", sample_words(transcode(source, "pcm_f32le"), 4, len(words)), 4)
    widened = transcode(source, "pcm_f64le")
    show("widened f64", sample_words(widened, 8, len(words)), 8)
    show("widen-narrow f32", sample_words(transcode(widened, "pcm_f32le"), 4, len(words)), 4)
    amplified = transcode(source, "pcm_f32le", "-af", "volume=2:precision=float")
    show("volume f32", sample_words(amplified, 4, len(words)), 4)


if __name__ == "__main__":
    main()
