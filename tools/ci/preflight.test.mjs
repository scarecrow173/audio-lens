import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { unhydratedLfsRows } from "./pr-scope.mjs";
import { localChangeInventory, localCommands, preflight } from "./preflight.mjs";

const scope = { mode: "adaptive", packages: ["al-media"], needLfs: true };
const pointers =
  "deadbeef - crates/al-media/tests/fixtures/real clip.mp4\n" +
  "deadcafe - crates/al-gui/tests/golden/snap.png\n" +
  "feedbeef * crates/al-media/tests/fixtures/already-present.mp4\r\n";
test("library fixture pointers block only the selected crate's preflight", () => {
  assert.deepEqual(unhydratedLfsRows(pointers, scope), [
    "crates/al-media/tests/fixtures/real clip.mp4",
  ]);
  const check = [];
  assert.throws(
    () =>
      preflight({
        scope,
        runCommand: (_program, [stage]) => check.push(stage),
        listLfs: () => pointers,
      }),
    /Git LFS fixtures are still pointers/,
  );
  assert.deepEqual(check, ["fmt"]);
});

test("clippy and nextest execute in order and test growth is warning-only", () => {
  const observed = [];
  preflight({
    scope,
    listLfs: () => "feedbeef * crates/al-media/tests/fixtures/already-present.mp4",
    sources: () => [{ path: "crates/al-media/tests/a.rs", head: "#[test]\nfn test() {}" }],
    analyze: (files) => {
      observed.push(files.at(0).path);
      return { warning: true, testLineDelta: 450, testCountDelta: 21 };
    },
    warn: (warning) => observed.push(warning.testCountDelta),
    runCommand: (program, [stage]) => observed.push(program, stage),
  });
  assert.deepEqual(observed, [
    "cargo",
    "fmt",
    "cargo",
    "clippy",
    "cargo",
    "nextest",
    "crates/al-media/tests/a.rs",
    21,
  ]);
  assert.equal(localCommands({ mode: "skip" }).length, 1);
  assert.ok(localCommands(scope).flat().includes("--no-tests=fail"));
  assert.ok(
    !localCommands(scope)
      .flat()
      .some((flag) => ["--profile", "--cargo-profile"].includes(flag)),
  );
});

function indexFixture(t, withOrigin = true) {
  const cwd = mkdtempSync(join(tmpdir(), "al-preflight-index-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const file = join(cwd, "lib.rs");
  const git = (...args) =>
    execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  git("init", "-q");
  writeFileSync(file, "fn base() {}\n");
  git("add", "lib.rs");
  git("-c", "user.name=fixture", "-c", "user.email=fixture@example.test", "commit", "-qm", "base");
  const base = git("rev-parse", "HEAD");
  if (withOrigin) git("update-ref", "refs/remotes/origin/main", base);
  return { cwd, file, git };
}

test("a reverted working copy cannot hide Rust changes still in the index", (t) => {
  const { cwd, file, git } = indexFixture(t);
  writeFileSync(file, "fn staged() {}\n");
  git("add", "lib.rs");
  writeFileSync(file, "fn base() {}\n");
  assert.equal(git("diff", "--name-only", "HEAD"), "");
  assert.equal(git("diff", "--cached", "--name-only", "HEAD"), "lib.rs");
  assert.deepEqual(localChangeInventory(null, cwd), {
    mode: "blocked",
    reason: "split-index",
    conflicts: ["lib.rs"],
  });
});

test("a staged deletion plus untracked recreation blocks even without origin/main", (t) => {
  const { cwd, file, git } = indexFixture(t, false);
  assert.equal(localChangeInventory(null, cwd), null);
  git("rm", "lib.rs");
  writeFileSync(file, "fn different() {}\n");
  assert.equal(git("ls-files", "--others", "--exclude-standard"), "lib.rs");
  assert.deepEqual(localChangeInventory(null, cwd), {
    mode: "blocked",
    reason: "split-index",
    conflicts: ["lib.rs"],
  });
});

test("staged and unstaged edits in different files are not mistaken for a split index", (t) => {
  const { cwd, file, git } = indexFixture(t);
  writeFileSync(file, "fn staged() {}\n");
  git("add", "lib.rs");
  writeFileSync(join(cwd, "README.md"), "doc update\n");
  // In this fixture the shared classifier is deliberately unavailable, so the
  // safe fallback is Full, not blocked and not docs-only despite the new README.
  assert.equal(localChangeInventory(null, cwd), null);
});

test("a staged removal with ignored worktree bytes still blocks preflight", (t) => {
  const { cwd, git } = indexFixture(t);
  writeFileSync(join(cwd, ".git", "info", "exclude"), "/lib.rs\n");
  git("rm", "--cached", "lib.rs");
  assert.equal(git("ls-files", "--others", "--exclude-standard"), "");
  assert.equal(git("diff", "--name-only"), "");
  assert.deepEqual(localChangeInventory(null, cwd), {
    mode: "blocked",
    reason: "split-index",
    conflicts: ["lib.rs"],
  });
});

test("a staged removal with an ignored dangling symlink also blocks preflight", {
  skip: process.platform === "win32" && "Creating symlinks may require Windows Developer Mode",
}, (t) => {
  const { cwd, file, git } = indexFixture(t, false);
  writeFileSync(join(cwd, ".git", "info", "exclude"), "/lib.rs\n");
  git("rm", "lib.rs");
  symlinkSync("does-not-exist.rs", file);
  assert.equal(git("ls-files", "--others", "--exclude-standard"), "");
  assert.deepEqual(localChangeInventory(null, cwd), {
    mode: "blocked",
    reason: "split-index",
    conflicts: ["lib.rs"],
  });
});

test("an already committed deletion with ignored worktree bytes blocks before push", (t) => {
  const { cwd, file, git } = indexFixture(t);
  git("rm", "lib.rs");
  git(
    "-c",
    "user.name=fixture",
    "-c",
    "user.email=fixture@example.test",
    "commit",
    "-qm",
    "delete",
  );
  // Without a replacement the branch's deletion is a legitimate change,
  // not a reason to block; this test uses no external shared classifier.
  assert.equal(localChangeInventory(null, cwd), null);
  writeFileSync(join(cwd, ".git", "info", "exclude"), "/lib.rs\n");
  writeFileSync(file, "fn ignored() {}\n");
  assert.equal(git("status", "--porcelain"), "");
  assert.equal(git("diff", "--cached", "--name-only", "HEAD"), "");
  assert.equal(git("diff", "--cached", "--name-only", "origin/main"), "lib.rs");
  assert.deepEqual(localChangeInventory(null, cwd), {
    mode: "blocked",
    reason: "recreated-deletion",
    conflicts: ["lib.rs"],
  });
});
