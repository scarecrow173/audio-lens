import assert from "node:assert/strict";
import test from "node:test";
import {
  compilerCacheMode,
  daemonEnvironments,
  reportCompilerCache,
  startCompilerCache,
} from "./compiler-cache.mjs";

test("only the daemon gets credentials and the repo-specific namespace", () => {
  const env = {
    RUNNER_OS: "Linux",
    ACTIONS_RUNTIME_TOKEN: "fixture",
    ACTIONS_RESULTS_URL: "fixture-url",
    "INPUT_GITHUB-TOKEN": "implicit",
    Github_Token: "ambient",
    GH_TOKEN: "ambient-gh",
    MISE_GITHUB_TOKEN: "ambient-mise",
    GIT_SSH_COMMAND: "fixture-deploy-key-path",
    SCCACHE_GHA_VERSION: "foreign",
    SCCACHE_GHA_RW_MODE: "READ_WRITE",
    SCCACHE_BUCKET: "unwanted",
  };
  const read = daemonEnvironments(env, "/tmp/fixture");
  assert.equal(read.remote.SCCACHE_GHA_VERSION, "audiolens-v1-Linux");
  assert.equal(read.remote.SCCACHE_GHA_RW_MODE, "READ_ONLY");
  assert.equal(read.remote.ACTIONS_RUNTIME_TOKEN, "fixture");
  for (const key of [
    "ACTIONS_RUNTIME_TOKEN",
    "ACTIONS_RESULTS_URL",
    "SCCACHE_GHA_VERSION",
    "SCCACHE_BUCKET",
  ]) {
    assert.equal(key in read.local, false);
  }
  assert.equal("SCCACHE_BUCKET" in read.remote, false);
  for (const key of [
    "INPUT_GITHUB-TOKEN",
    "Github_Token",
    "GH_TOKEN",
    "MISE_GITHUB_TOKEN",
    "GIT_SSH_COMMAND",
  ]) {
    assert.equal(key in read.local, false);
    assert.equal(key in read.remote, false);
  }
  assert.equal(daemonEnvironments({ RUNNER_OS: "Linux" }, "/tmp/fixture").remote, undefined);

  for (const os of ["Linux", "Windows", "macOS"]) {
    const full = daemonEnvironments(
      {
        ...env,
        GITHUB_EVENT_NAME: "workflow_dispatch",
        GITHUB_REF: "refs/heads/main",
        RUNNER_OS: os,
      },
      "/tmp/fixture",
      false,
    );
    assert.equal(full.remote.SCCACHE_GHA_VERSION, `audiolens-v1-${os}`);
    assert.equal(full.remote.SCCACHE_GHA_RW_MODE, "READ_WRITE");
    assert.equal(full.remote.ACTIONS_CACHE_SERVICE_V2, "on");
    assert.equal(full.local.ACTIONS_RUNTIME_TOKEN, undefined);
  }
  assert.throws(() => daemonEnvironments(env, "/tmp/fixture", false), /Only main Full CI/);
  assert.throws(
    () =>
      daemonEnvironments(
        { ...env, GITHUB_EVENT_NAME: "workflow_dispatch", GITHUB_REF: "refs/heads/not-main" },
        "/tmp/fixture",
        false,
      ),
    /Only main Full CI/,
  );
});

test("backend mode detection rejects unverified/unknown remotes", () => {
  assert.equal(
    compilerCacheMode({ cache_location: "ghac, name", effective_cache_mode: "ReadOnly" }),
    "remote-read-only",
  );
  assert.equal(
    compilerCacheMode({ cache_location: "ghac, name", effective_cache_mode: "ReadWrite" }),
    "remote-read-write",
  );
  assert.equal(compilerCacheMode({ cache_location: "ghac, name" }), undefined);
  assert.equal(compilerCacheMode({ cache_location: 'Local disk: "/tmp/local"' }), "local");
});

test("read-only proof requires zero writes and stops the daemon even on failure", async () => {
  for (const [mode, writes, valid] of [
    ["ReadOnly", 0, true],
    ["ReadOnly", 1, false],
    ["ReadWrite", 0, false],
    ["ReadOnly", undefined, false],
  ]) {
    const calls = [];
    const exec = {
      getExecOutput: async () => ({
        stdout: JSON.stringify({
          cache_location: "ghac, name",
          effective_cache_mode: mode,
          stats: { cache_writes: writes },
        }),
      }),
      exec: async (_, args, options) => {
        calls.push(args[0]);
        assert.equal(options.env.ACTIONS_RUNTIME_TOKEN, undefined);
      },
    };
    const report = reportCompilerCache({
      core: {},
      exec,
      mode: "remote-read-only",
      env: {
        RUSTC_WRAPPER: "/fixture/bin",
        SCCACHE_CONF: "/fixture/sccache.toml",
        ACTIONS_RUNTIME_TOKEN: "fixture",
      },
    });
    if (valid) await report;
    else await assert.rejects(report, /cache backend changed|zero writes/);
    assert.equal(calls.at(-1), "--stop-server");
  }
});

import { readFileSync } from "node:fs";

const files = [
  "../../.github/actions/verify/action.yml",
  "../../.github/actions/gpui-verify/action.yml",
];
const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
function namedStep(source, name) {
  const lines = source.split("\n");
  const index = lines.findIndex((line) => line.trim() === `- name: ${name}`);
  assert.notEqual(index, -1, name);
  const indent = lines[index].search(/\S/);
  const end = lines.findIndex(
    (line, current) => current > index && line.startsWith(`${" ".repeat(indent)}- name: `),
  );
  return lines.slice(index, end === -1 ? lines.length : end).join("\n");
}

test("existing Full CI compiler cache write mode executes on exact main only", () => {
  const guard =
    "github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && inputs.sccache_disable != '1'";
  for (const file of files) {
    const text = read(file);
    const start = namedStep(text, "Start compiler cache");
    assert.ok(start.includes(`if: ${guard}`));
    assert.ok(start.includes("await startCompilerCache({ core, exec, readOnly: false });"));
    const report = namedStep(text, "Report compiler cache results");
    assert.ok(report.includes(`if: always() && ${guard}`));
    assert.ok(report.includes("continue-on-error: true"));
    assert.doesNotMatch(
      text,
      /mozilla-actions\/sccache-action|jdx\/mise-action|mise (?:trust|install)/,
    );
    assert.doesNotMatch(text, /exportVariable\(['"]ACTIONS_/);
  }
});

test("all runners share one standard mise setup and only main verify saves", () => {
  const ci = read("../../.github/workflows/ci.yml");
  const pr = read("../../.github/workflows/pr-fast-check.yml");
  const daily = read("../../.github/workflows/daily-ci.yml");
  const expectedKey =
    "mise-ci-v1-{{platform}}-" +
    "$" +
    "{{ hashFiles('mise.toml', 'mise.lock', 'mise.ci.toml', 'mise.ci.lock') }}";
  const noLegacyCache =
    /mise_dir:|cache_key_prefix:|add_shims_to_path:|env: false|cache_save_post:|run: mise install|mise trust|mozilla-actions\/sccache-action/;
  const pin = "jdx/mise-action@9b200bcecbfd6303e69a4a261b2e09e3757440a7";
  const writer =
    "cache_save: " +
    "$" +
    "{{ github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' }}";

  const jobs = ci.split(/^ {2}(?:verify|verify-macos|gpui-verify|gpui-verify-macos):$/m).slice(1);
  assert.equal(jobs.length, 4);
  for (const [index, source] of jobs.entries()) {
    assert.doesNotMatch(source, noLegacyCache);
    assert.equal(source.split(pin).length, 2);
    const setup = namedStep(source, "Set up mise");
    assert.ok(setup.includes(expectedKey));
    assert.ok(setup.includes("install: true"));
    assert.ok(setup.includes("install_args:"));
    assert.ok(setup.includes(index < 2 ? writer : "cache_save: false"));
  }
  assert.ok(jobs[0].includes("--locked rust sccache git-lfs node prek uv biome actionlint"));
  assert.ok(jobs[1].includes("--locked rust sccache git-lfs node biome"));
  for (const job of jobs.slice(2)) assert.ok(job.includes("--locked rust sccache node"));
  const prSetup = namedStep(pr, "Set up CI toolchain");
  const prCache = namedStep(pr, "Start compiler cache");
  assert.ok(
    prSetup.includes(
      "scarecrow173/actions/actions/setup-ci-toolchain@7843cc16f844cc8e4beed83d1e702df31e5518c3",
    ),
  );
  assert.ok(prSetup.includes("'rust' || 'rust sccache'"));
  assert.ok(prSetup.includes('cache_save: "false"'));
  assert.ok(prSetup.includes('restore_cargo_cache: "false"'));
  assert.ok(
    prCache.includes(
      "scarecrow173/actions/actions/compiler-cache@7843cc16f844cc8e4beed83d1e702df31e5518c3",
    ),
  );
  assert.ok(prCache.includes("mode: read-only"));
  assert.ok(prCache.includes(`namespace: audiolens-v1-\${{ runner.os }}`));
  assert.doesNotMatch(
    pr,
    /jdx\/mise-action|Report compiler cache results|ACTIONS_RUNTIME_TOKEN|readOnly: false|continue-on-error/,
  );
  assert.doesNotMatch(daily, noLegacyCache);
  const dailySetup = namedStep(daily, "Set up CI toolchain");
  assert.ok(
    dailySetup.includes(
      "scarecrow173/actions/actions/setup-ci-toolchain@eef6c516ba96260b43d04e9ddf339a047ac5e86e",
    ),
  );
  assert.ok(dailySetup.includes("tools: node"));
  assert.ok(dailySetup.includes("cache_save: 'false'"));
  assert.ok(dailySetup.includes("restore_cargo_cache: 'false'"));
});

test("remote write mode never reaches a PR build and falls back to local", async (t) => {
  const { mkdtemp, rm } = await import("node:fs/promises");
  const { tmpdir } = await import("node:os");
  const { join } = await import("node:path");
  const temp = await mkdtemp(join(tmpdir(), "compiler-cache-test-"));
  t.after(() => rm(temp, { recursive: true, force: true }));
  const exported = {};
  const launches = [];
  let stats = { cache_location: 'Local disk: "fixture"' };
  const exec = {
    getExecOutput: async (binary, _args, { env }) => {
      assert.equal(env.ACTIONS_RUNTIME_TOKEN, undefined);
      return { stdout: binary === "mise" ? `${process.execPath}\n` : JSON.stringify(stats) };
    },
    exec: async (_binary, args, { env }) => {
      if (args[0] !== "--start-server") return;
      launches.push(env);
      stats = env.ACTIONS_RUNTIME_TOKEN
        ? { cache_location: "ghac, fixture", effective_cache_mode: "ReadWrite" }
        : { cache_location: 'Local disk: "fixture"' };
    },
  };
  const core = {
    setSecret: () => {},
    info: () => {},
    exportVariable: (key, value) => {
      exported[key] = value;
    },
    setOutput: (key, value) => {
      exported[key] = value;
    },
  };
  await startCompilerCache({
    core,
    exec,
    env: {
      RUNNER_TEMP: temp,
      RUNNER_OS: "Linux",
      ACTIONS_RUNTIME_TOKEN: "fixture",
      ACTIONS_RESULTS_URL: "fixture-url",
    },
  });
  assert.equal(launches.length, 2);
  assert.equal(launches[0].SCCACHE_GHA_RW_MODE, "READ_ONLY");
  assert.equal(launches[1].ACTIONS_RUNTIME_TOKEN, undefined);
  assert.equal(exported.mode, "local");
  assert.equal(exported.RUSTC_WRAPPER, process.execPath);
  assert.equal(exported.ACTIONS_RUNTIME_TOKEN, undefined);
});
