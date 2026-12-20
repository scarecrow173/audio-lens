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

test("PR restores standard mise tool caches from matching main Full Linux setups", () => {
  const pr = read("../../.github/workflows/pr-fast-check.yml");
  const full = read("../../.github/actions/gpui-verify/action.yml");
  const daily = read("../../.github/workflows/daily-ci.yml");
  const mainOnly = "github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main'";
  const actionPin = "uses: jdx/mise-action@9b200bcecbfd6303e69a4a261b2e09e3757440a7";
  const noCustomCache =
    /downloads-cas|actions\/cache\/(?:restore|save)|cache_save_post:|mise trust|run: mise install/;
  for (const text of [pr, full, daily]) assert.doesNotMatch(text, noCustomCache);
  assert.doesNotMatch(pr, /ACTIONS_RUNTIME_TOKEN/);
  assert.match(pr, /MISE_ENV: ci\n {2}MISE_ENABLE_TOOLS: rust/);
  assert.match(read("../../.github/workflows/ci.yml"), /MISE_ENV: ci/);

  for (const [name, tool] of [
    ["Set up mise Rust", "rust"],
    ["Set up mise sccache", "sccache"],
  ]) {
    const consumer = namedStep(pr, name);
    const producer = namedStep(full, name);
    for (const step of [consumer, producer]) {
      assert.ok(step.includes(actionPin));
      assert.ok(step.includes("install: true"));
      assert.ok(step.includes("cache: true"));
      assert.ok(step.includes(`cache_key_prefix: audiolens-mise-${tool}-v1`));
      assert.ok(step.includes(`audiolens-mise-pr-${tool}`));
    }
    assert.ok(consumer.includes(`install_args: --locked ${tool}`));
    assert.ok(consumer.includes("cache_save: false"));
    assert.ok(producer.includes(`cache_save: \${{ ${mainOnly} }}`));
    if (tool === "sccache") {
      assert.ok(producer.includes(`if: runner.os == 'Linux' && ${mainOnly} &&`));
      assert.ok(consumer.includes("continue-on-error: true"));
      assert.ok(producer.includes("continue-on-error: true"));
      assert.ok(producer.includes("MISE_ENABLE_TOOLS: sccache"));
      assert.ok(producer.includes("install_args: --locked sccache"));
    } else {
      assert.ok(
        producer.includes("runner.os == 'Linux' && '--locked rust' || '--locked rust node'"),
      );
    }
  }
  const fullOnlyNode = namedStep(full, "Set up mise Full-only Node");
  assert.ok(fullOnlyNode.includes(actionPin));
  assert.ok(fullOnlyNode.includes("install_args: --locked node"));
  assert.ok(fullOnlyNode.includes("cache: false"));
  assert.ok(fullOnlyNode.includes("cache_save: false"));
  assert.doesNotMatch(pr, /Set up mise Full-only Node/);
  assert.ok(pr.indexOf("Start compiler cache") < pr.indexOf("Set up mise Rust"));
  assert.ok(full.indexOf("Cleanup credential") < full.indexOf("Set up mise sccache"));
  assert.ok(namedStep(daily, "Set up mise").includes("install_args: --locked node"));
  assert.ok(namedStep(daily, "Set up mise").includes("cache_save: false"));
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
