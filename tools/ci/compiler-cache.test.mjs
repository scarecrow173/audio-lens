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
  for (const key of ["INPUT_GITHUB-TOKEN", "Github_Token", "GH_TOKEN", "MISE_GITHUB_TOKEN"]) {
    assert.equal(key in read.local, false);
    assert.equal(key in read.remote, false);
  }
  assert.equal(daemonEnvironments({ RUNNER_OS: "Linux" }, "/tmp/fixture", false).remote, undefined);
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
test("existing Full CI compiler cache credential actions execute on exact main only", () => {
  for (const file of files) {
    const text = read(file);
    for (const name of [
      "Set up sccache",
      "Export sccache GHA backend env",
      "Verify sccache environment",
      "sccache statistics",
    ]) {
      assert.ok(
        text.includes(
          `- name: ${name}\n      if: github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && inputs.sccache_disable != '1'`,
        ),
        `${file}: ${name}`,
      );
    }
  }
});

test("PR uses exact-key download restore only; Linux Full writes from main only", () => {
  const pr = read("../../.github/workflows/pr-fast-check.yml");
  const full = read("../../.github/actions/gpui-verify/action.yml");
  assert.match(pr, /actions\/cache\/restore@[a-f0-9]{40}/);
  assert.doesNotMatch(pr, /actions\/cache\/save|restore-keys:|ACTIONS_RUNTIME_TOKEN/);
  for (const text of [pr, full]) {
    assert.match(text, /audiolens-mise\/downloads-cas/);
    assert.match(text, /hashFiles\('mise.toml', 'mise.lock', 'mise.ci.toml', 'mise.ci.lock'\)/);
  }
  assert.match(
    full,
    /- name: Save validated mise downloads from main Full CI\n {6}if: runner.os == 'Linux' && github.event_name == 'workflow_dispatch' && github.ref == 'refs\/heads\/main' /,
  );
  assert.match(full, /key: \$\{\{ steps.mise-downloads.outputs.cache-primary-key \}\}/);
  assert.match(pr, /cache: false/);
  assert.match(pr, /steps.mise-downloads.outputs.cache-hit == 'true'/);
  assert.match(full, /audiolens-mise-nonexact/);
  for (const text of [full, read("../../.github/workflows/ci.yml")]) {
    const setups = text.split(/uses: jdx\/mise-action@[^\n]+\n/).slice(1);
    assert.ok(setups.length > 0);
    for (const setup of setups)
      assert.match(
        setup,
        /^\s+with:\n\s+install: false\n\s+cache_save: \$\{\{ github.event_name == 'workflow_dispatch' && github.ref == 'refs\/heads\/main' \}\}/,
      );
  }
  assert.match(
    read("../../.github/workflows/daily-ci.yml"),
    /uses: jdx\/mise-action@[^\n]+\n\s+with:\n\s+install: false\n\s+cache_save: false/,
  );
  assert.match(full, /id: seed-mise-downloads\n.*\n\s+continue-on-error: true/);
  assert.match(full, /steps.seed-mise-downloads.outcome == 'success'/);
  assert.match(full, /test -s "\$cas\/pins\/sha256\/\$digest.json"/);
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
