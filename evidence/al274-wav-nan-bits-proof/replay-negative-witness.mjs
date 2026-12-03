// Run from the repository root. Expected Fail is evidence, never a proof Pass.
// Temporary additions are restored byte for byte even when the command fails.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";

const dir = "evidence/al274-wav-nan-bits-proof";
const mode = process.argv[2];
assert.ok(["native", "kani", "mutation"].includes(mode), "use native, kani or mutation");
const native = mode === "native";
const mutation = mode === "mutation";
const source = native ? "crates/al-media/tests/formal_wav.rs" : "crates/al-media/src/wav.rs";
const runner = "tools/run-formal-kani.mjs";
const files = native || mutation ? [source] : [source, runner];
const before = new Map(files.map((file) => [file, fs.readFileSync(file)]));
const hash = (bytes) => crypto.createHash("sha256").update(bytes).digest("hex");
const record = { mode, started_at: new Date().toISOString(), expected: "Fail", files: {} };
const started = performance.now();
try {
  if (mutation) {
    const text = before.get(source).toString();
    const original = "f64::from(f32::from_le_bytes(bytes))";
    assert.equal(text.split(original).length, 2);
    fs.writeFileSync(source, text.replace(original, "f64::from(f32::from_le_bytes(bytes)) * 0.0"));
  } else {
    fs.appendFileSync(source, `\n${fs.readFileSync(`${dir}/${mode}-witness.rs.txt`, "utf8")}`);
  }
  if (!native && !mutation) {
    const text = before.get(runner).toString();
    assert.equal(text.split("const HARNESSES = [").length, 2);
    fs.writeFileSync(
      runner,
      text.replace(
        "const HARNESSES = [",
        'const HARNESSES = [\n  "spike_wav_nan_bits_round_trip_exact",',
      ),
    );
  }
  const args = native
    ? ["run", "test", "al-media", "--test", "formal_wav", "wav_nan_bits_negative_witness"]
    : ["run", "test-formal-kani"];
  const env = { ...process.env };
  delete env.AL_KANI_HARNESS_GROUP;
  delete env.AL_KANI_HARNESSES;
  if (!native) {
    env.AL_KANI_HARNESSES = mutation
      ? "wav_pcm_float32_sample_exact"
      : "spike_wav_nan_bits_round_trip_exact";
    env.AL_KANI_TIMEOUT_MS = "600000";
    env.AL_KANI_LOG_DIR = `${dir}/kani/${mutation ? "mutation" : "negative-witness"}`;
  }
  record.command = `mise ${args.join(" ")}`;
  const result = spawnSync("mise", args, {
    env,
    encoding: "utf8",
    timeout: 660000,
    maxBuffer: 64 * 1024 * 1024,
  });
  fs.writeFileSync(
    `${dir}/${mode}-negative-witness.txt`,
    `${result.stdout ?? ""}\n${result.stderr ?? ""}`,
  );
  record.exit_code = result.status;
  record.error = result.error?.message ?? null;
  record.elapsed_ms = Math.round(performance.now() - started);
  record.peak_memory = native
    ? "unmeasured; parent process RSS is not child peak"
    : `see ${env.AL_KANI_LOG_DIR}/verdict.json`;
  record.raw_verdict = native
    ? null
    : JSON.parse(fs.readFileSync(`${env.AL_KANI_LOG_DIR}/verdict.json`, "utf8")).verdict;
  record.expected_failure_detected = native
    ? result.status === 101 && /f32 NaN bit preservation violated/.test(result.stdout ?? "")
    : result.status === 1 && record.raw_verdict === "fail";
  if (!native && !mutation && result.status === 0 && record.raw_verdict === "pass") {
    record.semantic_validity =
      "Rejected: Kani success disagrees with the native production counterexample; no NaN bit-preservation assurance";
  }
} finally {
  for (const [file, bytes] of before) {
    fs.writeFileSync(file, bytes);
    const after = fs.readFileSync(file);
    record.files[file] = {
      before_sha256: hash(bytes),
      after_sha256: hash(after),
      byte_for_byte: bytes.equals(after),
    };
    assert.ok(bytes.equals(after));
  }
  fs.writeFileSync(`${dir}/${mode}-negative-witness.json`, `${JSON.stringify(record, null, 2)}\n`);
}
assert.ok(
  record.expected_failure_detected || record.semantic_validity,
  "expected violation was not detected; inspect raw evidence",
);
console.log(JSON.stringify(record));
