import { spawnSync } from "node:child_process";
import fs from "node:fs";

const dir = "evidence/al274-wav-nan-bits-proof";
const checks = [];
for (const [name, args, extraEnv] of [
  ["fmt", ["run", "fmt"]],
  ["check", ["run", "check", "al-media"]],
  ["lint", ["run", "lint", "al-media"]],
  ["test", ["run", "test", "al-media"]],
  ["test-formal", ["run", "test-formal"]],
  ...["wav-pcm-float-conversion", "wav-writer-float-encode"].map((group) => [
    group,
    ["run", "test-formal-kani"],
    {
      AL_KANI_HARNESS_GROUP: group,
      AL_KANI_TIMEOUT_MS: "600000",
      AL_KANI_LOG_DIR: `${dir}/kani/post-revert/${group}`,
    },
  ]),
]) {
  const started = performance.now();
  const started_at = new Date().toISOString();
  const env = { ...process.env };
  delete env.AL_KANI_HARNESS_GROUP;
  delete env.AL_KANI_HARNESSES;
  Object.assign(env, extraEnv);
  const result = spawnSync("mise", args, {
    env,
    encoding: "utf8",
    timeout: 1300000,
    maxBuffer: 64 * 1024 * 1024,
  });
  fs.writeFileSync(`${dir}/${name}.txt`, `${result.stdout ?? ""}\n${result.stderr ?? ""}`);
  checks.push({
    name,
    command: `mise ${args.join(" ")}`,
    started_at,
    elapsed_ms: Math.round(performance.now() - started),
    exit_code: result.status,
    error: result.error?.message ?? null,
    env: extraEnv ?? {},
    result: result.status === 0 ? "Pass" : "Fail",
  });
  fs.writeFileSync(`${dir}/checks.json`, `${JSON.stringify(checks, null, 2)}\n`);
  console.log(JSON.stringify(checks.at(-1)));
}
if (checks.some((check) => check.result !== "Pass")) process.exitCode = 1;
