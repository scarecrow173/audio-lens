import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, posix } from "node:path";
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
  env.GIT_CONFIG_GLOBAL = join(cwd, "empty-global.gitconfig");
  writeFileSync(env.GIT_CONFIG_GLOBAL, "");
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

test("reject newly tracked plans and archives, not unrelated names, source or untracked notes", (t) => {
  const { put, stage, check } = fixture(t);
  stage("crates/al-job/src/plan/render.rs");
  stage("ui/src/archive/index.ts");
  stage("docs/adr/archive-format.md");
  stage("tools/planner/index.mjs");
  put("plans/private.md");
  check(0, []);
  const paths = [
    "docs/tasks/issue-127-obs-noninterference.md",
    "docs/tasks/next.md",
    "docs/PlAnS/item.MD",
    "docs/アーカイブ/old.md",
    "ArChiVeS/2026/log.txt",
    "notes/.planning/week 2/task.md",
    "docs/archived/.gitkeep",
    "crates/al-job/src/plan/readme.md",
    "docs/implementation-plans/next.rst",
  ];
  for (const path of paths) stage(path);
  check(1, paths);
});

test("rename and already committed entries cannot evade the index gate", (t) => {
  const { git, put, stage, check } = fixture(t);
  stage("notes/active.md");
  put("docs/archive/.keep");
  git("mv", "notes/active.md", "docs/archive/moved.md");
  check(1, ["docs/archive/moved.md"]);
  git(
    "-c",
    "user.name=Fixture",
    "-c",
    "user.email=test@example.invalid",
    "commit",
    "-qm",
    "fixture",
  );
  check(1, ["docs/archive/moved.md"]);
  git("rm", "--cached", "--quiet", "docs/archive/moved.md");
  check(0, []);
});

test("残した設計・運用資料とスキルに実際のリンクがある", () => {
  const files = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" })
    .split("\0")
    .filter(Boolean);
  const tracked = new Set(files);
  const targets = new Set();
  const routers = files.filter(
    (path) =>
      ["README.md", "AGENTS.md"].includes(path) ||
      (path.startsWith("docs/") && path.endsWith("/README.md")) ||
      (path.startsWith(".agents/skills/") && /\/(SKILL|README)\.md$/.test(path)),
  );
  for (const router of routers) {
    const body = execFileSync("git", ["show", `:${router}`], { encoding: "utf8" });
    for (const [, href] of body.matchAll(/\]\(([^\s)#]+\.md)(?:#[^)]*)?\)/g)) {
      if (/^[a-z]+:/i.test(href)) continue;
      const file = posix.join(posix.dirname(router), decodeURIComponent(href));
      assert.ok(tracked.has(file), `${router}: missing ${file}`);
      targets.add(file);
    }
  }
  for (const path of files) {
    if (/^(docs\/|\.agents\/skills\/).*\.md$/.test(path) || path === "POLICIES.md") {
      assert.ok(targets.has(path), `no router link to ${path}`);
    }
  }
});
