import { constants } from "node:fs";
import fs from "node:fs/promises";
import path from "node:path";

const CACHE_MODES = new Set(["local", "remote-read-only", "remote-read-write"]);

export function compilerCacheMode(stats) {
  if (/^Local disk:/i.test(stats?.cache_location ?? "")) return "local";
  if (/^ghac(?:,|$)/i.test(stats?.cache_location ?? "")) {
    if (stats.effective_cache_mode === "ReadOnly") return "remote-read-only";
    if (stats.effective_cache_mode === "ReadWrite") return "remote-read-write";
  }
}

function mayWriteCompilerCache(env) {
  return env.GITHUB_EVENT_NAME === "workflow_dispatch" && env.GITHUB_REF === "refs/heads/main";
}

export function daemonEnvironments(env, home, readOnly = true) {
  if (!readOnly && !mayWriteCompilerCache(env)) {
    throw new Error("Only main Full CI can write the compiler cache");
  }
  const local = { ...env };
  for (const key of Object.keys(local)) {
    const name = key.toUpperCase();
    if (
      name.startsWith("SCCACHE_") ||
      name.startsWith("ACTIONS_") ||
      name.startsWith("INPUT_") ||
      ["GITHUB_TOKEN", "GH_TOKEN", "MISE_GITHUB_TOKEN", "GIT_SSH_COMMAND"].includes(name)
    ) {
      delete local[key];
    }
  }
  local.SCCACHE_CONF = path.join(home, "sccache.toml");
  local.SCCACHE_DIR = path.join(home, "cache");
  const remote = { ...local };
  if (env.RUNNER_OS && env.ACTIONS_RUNTIME_TOKEN && env.ACTIONS_RESULTS_URL) {
    remote.ACTIONS_RUNTIME_TOKEN = env.ACTIONS_RUNTIME_TOKEN;
    remote.ACTIONS_RESULTS_URL = env.ACTIONS_RESULTS_URL;
    remote.ACTIONS_CACHE_SERVICE_V2 = "on";
    remote.SCCACHE_GHA_VERSION = `audiolens-v1-${env.RUNNER_OS}`;
    remote.SCCACHE_GHA_RW_MODE = readOnly ? "READ_ONLY" : "READ_WRITE";
    return { local, remote };
  }
  return { local };
}

async function readStats(exec, bin, env) {
  const result = await exec.getExecOutput(bin, ["--show-stats", "--stats-format=json"], {
    env,
    silent: true,
  });
  return JSON.parse(result.stdout);
}

export async function startCompilerCache({ core, exec, env = process.env, readOnly = true }) {
  const home = await fs.mkdtemp(path.join(env.RUNNER_TEMP, "audio-lens-sccache-"));
  const { local, remote } = daemonEnvironments(env, home, readOnly);
  await fs.writeFile(local.SCCACHE_CONF, "", { mode: 0o600 });
  // Locate the exact mise binary without sending credentials to mise or Cargo.
  const result = await exec.getExecOutput("mise", ["which", "sccache"], {
    env: { ...local, MISE_ENABLE_TOOLS: "sccache" },
    silent: true,
  });
  const bin = result.stdout.trim();
  if (!path.isAbsolute(bin) || !(await fs.stat(bin)).isFile())
    throw new Error("mise did not resolve a pinned sccache executable");
  await fs.access(bin, constants.X_OK);

  async function tryStart(cacheEnv, expected) {
    try {
      await exec.exec(bin, ["--start-server"], { env: cacheEnv, silent: true });
      const stats = await readStats(exec, bin, local);
      return compilerCacheMode(stats) === expected;
    } catch {
      return false;
    }
  }

  let mode;
  if (remote) {
    core.setSecret(remote.ACTIONS_RUNTIME_TOKEN);
    const expected = readOnly ? "remote-read-only" : "remote-read-write";
    if (await tryStart(remote, expected)) mode = expected;
  }
  if (!mode) {
    await exec.exec(bin, ["--stop-server"], { env: local, silent: true, ignoreReturnCode: true });
    if (await tryStart(local, "local")) mode = "local";
  }
  if (!mode) {
    core.warning("Compiler cache NotRun; build and tests will run without it.");
    return;
  }
  // Runtime credentials are scoped to the daemon above, never to later build steps.
  core.exportVariable("SCCACHE_CONF", local.SCCACHE_CONF);
  core.exportVariable("SCCACHE_DIR", local.SCCACHE_DIR);
  core.exportVariable("RUSTC_WRAPPER", bin);
  core.setOutput("mode", mode);
  core.info(`Compiler cache mode: ${mode}`);
}

export async function reportCompilerCache({ core, exec, mode, env = process.env }) {
  if (!mode) {
    core.info("Compiler cache NotRun; see the build and test steps separately.");
    return;
  }
  if (
    !CACHE_MODES.has(mode) ||
    !env.RUSTC_WRAPPER ||
    (mode === "remote-read-write" && !mayWriteCompilerCache(env))
  )
    throw new Error("Invalid compiler cache setup result");
  const bin = env.RUSTC_WRAPPER;
  const { local } = daemonEnvironments(env, path.dirname(env.SCCACHE_CONF));
  try {
    const stats = await readStats(exec, bin, local);
    if (compilerCacheMode(stats) !== mode)
      throw new Error("Compiler cache backend changed after setup");
    if (mode === "remote-read-only" && stats.stats?.cache_writes !== 0) {
      throw new Error(
        "The PR/non-main compiler cache must report zero writes in effective ReadOnly mode",
      );
    }
    await exec.exec(bin, ["--show-stats"], { env: local });
  } finally {
    await exec.exec(bin, ["--stop-server"], { env: local, silent: true, ignoreReturnCode: true });
  }
}
