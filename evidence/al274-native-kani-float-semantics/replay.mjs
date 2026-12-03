// Run via mise from the repository root with exclusive access to the worktree and WSL mirror.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";

const dir = "evidence/al274-native-kani-float-semantics";
const previous = "evidence/al274-wav-nan-bits-proof";
const source = "crates/al-media/src/wav.rs";
const integration = "crates/al-media/tests/formal_wav.rs";
const runner = "tools/run-formal-kani.mjs";
const group = "wav-nan-diagnostic";
const files = [source, integration, runner];
const before = new Map(files.map((file) => [file, fs.readFileSync(file)]));
const diagnostic = fs.readFileSync(`${dir}/diagnostic.rs.txt`, "utf8");
const names = [...diagnostic.matchAll(/fn (diag_wav_nan_\w+)\(/g)].map((entry) => entry[1]);
assert.ok(names.length > 0);
const record = { executions: [], restored: {} };

function run(name, args, env = process.env) {
  const started = performance.now();
  const result = spawnSync("mise", args, {
    env,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const output = `${result.stdout ?? ""}\n${result.stderr ?? ""}`;
  fs.writeFileSync(`${dir}/${name}.txt`, `${output.replace(/\r\n/g, "\n").trimEnd()}\n`);
  record.executions.push({
    name,
    command: ["mise", ...args],
    platform: process.platform,
    exit: result.status,
    error: result.error?.message ?? null,
    elapsed_ms: Math.round(performance.now() - started),
  });
}

function replaceOnce(text, token, replacement) {
  assert.equal(text.split(token).length, 2);
  return text.replace(token, () => replacement);
}

try {
  fs.appendFileSync(source, `\n${diagnostic}`);
  fs.appendFileSync(
    integration,
    `\n${fs.readFileSync(`${previous}/native-witness.rs.txt`, "utf8")}`,
  );
  run("native-public", [
    "run",
    "test",
    "al-media",
    "--test",
    "formal_wav",
    "wav_nan_bits_negative_witness",
  ]);
  run("native-scalar", ["run", "test", "al-media", "--lib", "native_scalar_nan_diagnostic"]);

  let registry = before.get(runner).toString("utf8");
  registry = replaceOnce(
    registry,
    "const HARNESS_GROUPS = {",
    `const HARNESS_GROUPS = {\n  "${group}": ${JSON.stringify(names)},`,
  );
  registry = replaceOnce(
    registry,
    "const HARNESSES = [",
    `const HARNESSES = [\n  ${names.map((name) => JSON.stringify(name)).join(",\n  ")},`,
  );
  fs.writeFileSync(runner, registry);
  const env = { ...process.env };
  delete env.AL_KANI_HARNESSES;
  env.AL_KANI_HARNESS_GROUP = group;
  env.AL_KANI_TIMEOUT_MS = "600000";
  env.AL_KANI_LOG_DIR = `${dir}/kani/diagnostic`;
  run("kani-diagnostic", ["run", "test-formal-kani"], env);
} finally {
  for (const [file, bytes] of before) {
    fs.writeFileSync(file, bytes);
    const after = fs.readFileSync(file);
    const hash = (value) => createHash("sha256").update(value).digest("hex");
    record.restored[file] = {
      before_sha256: hash(bytes),
      after_sha256: hash(after),
      byte_for_byte: bytes.equals(after),
    };
  }
  fs.writeFileSync(`${dir}/replay.json`, `${JSON.stringify(record, null, 2)}\n`);
  assert.ok(Object.values(record.restored).every((file) => file.byte_for_byte));
}
