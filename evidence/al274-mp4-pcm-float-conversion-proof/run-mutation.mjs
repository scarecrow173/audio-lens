import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { fileURLToPath } from "node:url";

const evidence = new URL("./", import.meta.url);
const source = new URL("../../crates/al-media/src/mp4.rs", evidence);
const output = process.argv.includes("--recheck")
  ? new URL("recheck-main-45f5c1d/", evidence)
  : evidence;
const record = new URL("mutation-revert/", output);
const canonical = process.argv[2] === "--canonical";
const lane = canonical ? "kani-mutation" : "kani-mutation-candidate";
const before = fs.readFileSync(source);
const hash = (data) => createHash("sha256").update(data).digest("hex");
let text = before.toString("utf8");
for (const type of ["f32", "f64"]) {
  const original = `${type}::from_be_bytes(bytes)`;
  if (text.split(original).length !== 2) throw new Error(`ambiguous mutation: ${original}`);
  text = text.replace(original, `${type}::from_le_bytes(bytes)`);
}
const mutated = Buffer.from(text, "utf8");
if (!Buffer.from(before.toString("utf8"), "utf8").equals(before)) {
  throw new Error("source is not valid UTF-8");
}

function restore() {
  if (!fs.readFileSync(source).equals(mutated)) {
    throw new Error("source changed during mutation; refusing to overwrite");
  }
  fs.writeFileSync(source, before);
  const restored = fs.readFileSync(source);
  fs.writeFileSync(
    new URL(`${lane}.sha256.txt`, record),
    `before ${hash(before)}\nmutated ${hash(mutated)}\nrestored ${hash(restored)}\n`,
  );
  if (!restored.equals(before)) throw new Error("source did not round-trip byte-for-byte");
}

let status;
try {
  fs.writeFileSync(source, mutated);
  const result = spawnSync(
    canonical ? "mise" : process.execPath,
    canonical
      ? ["run", "test-formal-kani"]
      : [fileURLToPath(new URL("run-candidate.mjs", evidence))],
    {
      encoding: "utf8",
      env: {
        ...process.env,
        AL_KANI_HARNESS_GROUP: canonical ? "mp4-pcm-float-conversion" : "",
        AL_KANI_HARNESSES: canonical
          ? ""
          : "mp4_pcm_float32_sample_exact,mp4_pcm_float64_sample_exact",
        AL_KANI_TIMEOUT_MS: "600000",
        AL_KANI_LOG_DIR: fileURLToPath(new URL(`${lane}/`, output)),
      },
    },
  );
  fs.mkdirSync(new URL(`${lane}/`, output), { recursive: true });
  fs.writeFileSync(
    new URL(`${lane}/command.txt`, output),
    `${result.stdout ?? ""}${result.stderr ?? ""}`,
  );
  status = result.status;
  fs.writeFileSync(new URL(`${lane}/command.exitcode`, output), `${status}\n`);
  if (result.error) throw result.error;
} finally {
  restore();
}
const verdict = JSON.parse(fs.readFileSync(new URL(`${lane}/verdict.json`, output), "utf8"));
const detected =
  status === 1 &&
  verdict.verdict === "fail" &&
  verdict.details?.length === 2 &&
  verdict.details.every((detail) => detail.bad && !detail.timedOut);
process.exitCode = detected ? 0 : 1;
