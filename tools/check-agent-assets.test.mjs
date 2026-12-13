import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { devNull, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./check-agent-assets.mjs", import.meta.url));
const ignore = readFileSync(new URL("../.gitignore", import.meta.url), "utf8");

function fixture(t) {
  const cwd = mkdtempSync(join(tmpdir(), "al agent check "));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  // hook から実行しても親の index / worktree に触れない。
  const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^GIT_/i.test(k)));
  env.GIT_CONFIG_NOSYSTEM = "1";
  env.GIT_CONFIG_GLOBAL = devNull;
  const opts = { cwd, env, encoding: "utf8" };
  const git = (...args) => execFileSync("git", args, opts);
  const put = (path, body = "fixture\n") => {
    const file = join(cwd, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, body);
  };
  const stage = (path, body) => {
    put(path, body);
    git("add", "-f", "--", path);
  };
  const check = (status, expected) => {
    const got = spawnSync(process.execPath, [script], opts);
    assert.ifError(got.error);
    assert.equal(got.status, status, got.stderr);
    for (const value of expected) assert.ok(got.stderr.includes(value), got.stderr);
  };
  git("init", "--quiet", "--template=");
  stage(".gitignore", ignore);
  for (const path of ["AGENTS.md", "apm.yml", "apm.lock.yaml"]) stage(path);
  return { git, put, stage, check };
}

test("repo-owned skill, CI, evidence, untracked deployments and unstaged edits are safe", (t) => {
  const { put, stage, check } = fixture(t);
  stage(".agents/skills/verify-audio-lens/SKILL.md");
  stage(".agents/skills/verify-audio-lens/features/test.md");
  stage(".github/workflows/ci.yml");
  stage("evidence/check.log");
  stage("apm_modules-notes/README.md");
  put("apm_modules/ignored.md");
  put(".gitignore", "");
  check(0, []);
});

test("force-added deployments and names adjacent to the allowed skill are rejected together", (t) => {
  const { put, stage, check } = fixture(t);
  const paths = [
    "apm_modules/pkg/agent.md",
    ".agents/skills/verify-audio-lens-copy/SKILL.md",
    ".github/instructions/read me.md",
    ".codex/config.toml",
    ".claude/hooks/run",
    ".cursor/mcp.json",
    ".windsurf/workflows/run",
    ".vscode/mcp.json",
    ".mcp.json",
  ];
  for (const path of paths) stage(path);
  put(".gitignore", "");
  check(1, paths);
});

test("index deletion fails even if lockfile exists in worktree", (t) => {
  const { git, check } = fixture(t);
  git("rm", "--cached", "--quiet", "apm.lock.yaml");
  check(1, ["apm.lock.yaml"]);
});

test("missing, duplicate or empty rule section fails closed", (t) => {
  const { stage, check } = fixture(t);
  for (const bad of ["", ignore + ignore, "# BEGIN apm-generated\n# END apm-generated\n"]) {
    stage(".gitignore", bad);
    check(1, ["apm-generated"]);
  }
});
