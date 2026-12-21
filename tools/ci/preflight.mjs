import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { lstatSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import {
  scopeForChanges,
  unhydratedLfsRows,
  validChangedPath,
  verificationCommands,
} from "./pr-scope.mjs";

const MAX_SOURCE_BYTES = 1024 * 1024;
const SHARED_PRECHECK_PIN = "a48f77b2d52321713454f1263595dcd716e7af11";
const SHARED_PRECHECK_SHA256 = "6a58b1aa0a1dc2185d8b462016da4f395750d209e2ca5c7bc84bd44d952de6fc";

export async function loadSharedPrecheck({
  bundle = new URL("../../.ci-shared/actions/actions/pr-precheck/dist/index.mjs", import.meta.url),
  download = fetch,
} = {}) {
  let body;
  try {
    body = readFileSync(bundle);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    const url = `https://raw.githubusercontent.com/scarecrow173/actions/${SHARED_PRECHECK_PIN}/actions/pr-precheck/dist/index.mjs`;
    const response = await download(url, { signal: AbortSignal.timeout(3500), redirect: "error" });
    if (!response.ok) throw new Error("pinned precheck download failed");
    body = Buffer.from(await response.arrayBuffer());
  }
  if (
    body.length > 64 * 1024 ||
    createHash("sha256").update(body).digest("hex") !== SHARED_PRECHECK_SHA256
  ) {
    throw new Error("pinned precheck content mismatch");
  }
  return import(`data:text/javascript;base64,${body.toString("base64")}`);
}

export function localCommands(scope) {
  // Unlike the hosted product gate, Stage 0 is a short feedback loop.
  return scope.mode === "skip"
    ? [["cargo", "fmt", "--all", "--", "--check"]]
    : verificationCommands(scope, { local: true }).slice(0, 3);
}

export function preflight({ scope, runCommand, listLfs, analyze, sources, warn }) {
  try {
    for (const [index, [program, ...args]] of localCommands(scope).entries()) {
      if (index === 1 && scope.needLfs) {
        const missing = unhydratedLfsRows(listLfs(), scope);
        if (missing.length) {
          throw new Error(
            `Git LFS fixtures are still pointers. Run git lfs pull and retry; first: ${missing[0]}`,
          );
        }
      }
      runCommand(program, args);
    }
  } finally {
    if (analyze) {
      try {
        const { warning, testLineDelta, sourceLineDelta, testCountDelta } = analyze(sources());
        if (warning)
          warn({
            testLineDelta,
            sourceLineDelta,
            testCountDelta,
            message: "Inspect duplicated test setup; do not remove necessary coverage.",
          });
      } catch (error) {
        warn({ message: `Test growth could not be measured: ${error.message}` });
      }
    }
  }
}

function runText(program, args) {
  return execFileSync(program, args, { encoding: "utf8", maxBuffer: 4 * MAX_SOURCE_BYTES });
}

/** Compare the worktree (staged, unstaged and untracked) to one immutable base. */
export function localChangeInventory(shared, cwd = process.cwd()) {
  const git = (...args) =>
    execFileSync("git", ["--literal-pathspecs", ...args], {
      cwd,
      maxBuffer: 4 * MAX_SOURCE_BYTES,
      stdio: ["ignore", "pipe", "pipe"],
    });
  const names = (bytes) => {
    if (bytes.length === 0) return [];
    const files = new TextDecoder("utf-8", { fatal: true }).decode(bytes).split("\0");
    if (files.pop() !== "" || !files.every(validChangedPath)) throw new Error("invalid diff paths");
    return files;
  };
  // Index deletions may hide ignored bytes that Cargo would still read.
  // lstat also sees a dangling replacement and does not follow that symlink.
  const recreatedDeletions = (base) =>
    names(
      git("diff", "--cached", "--name-only", "--diff-filter=D", "-z", "--no-renames", base, "--"),
    ).filter((file) => {
      try {
        lstatSync(resolve(cwd, file));
        return true;
      } catch (error) {
        if (error.code === "ENOENT" || error.code === "ENOTDIR") return false;
        throw error;
      }
    });
  let untracked;
  try {
    // Index safety is distinct from main-relative scope. Neither verifying
    // different working bytes nor having no origin/main proves a staged change.
    const staged = new Set(
      names(git("diff", "--cached", "--name-only", "-z", "--no-renames", "HEAD", "--")),
    );
    const unstaged = names(git("diff", "--name-only", "-z", "--no-renames", "--"));
    untracked = names(git("ls-files", "--others", "--exclude-standard", "-z"));
    const conflicts = [
      ...new Set([...unstaged, ...untracked, ...recreatedDeletions("HEAD")]),
    ].filter((file) => staged.has(file));
    if (conflicts.length > 0) return { mode: "blocked", reason: "split-index", conflicts };
  } catch {
    return { mode: "blocked", reason: "index-unavailable", conflicts: [] };
  }
  let base;
  try {
    base = git("merge-base", "origin/main", "HEAD").toString().trim();
  } catch {
    return null;
  }
  if (!/^[0-9a-f]{40}$/.test(base)) return null;
  try {
    // HEAD may already contain the removal. Check the same comparison used
    // for push scope, before Cargo or any untrusted/unknown-scope fallback.
    const conflicts = recreatedDeletions(base);
    if (conflicts.length > 0) return { mode: "blocked", reason: "recreated-deletion", conflicts };
  } catch {
    return { mode: "blocked", reason: "index-unavailable", conflicts: [] };
  }
  try {
    const tracked = git("diff", "--raw", "-z", "--no-renames", "--no-ext-diff", base, "--");
    if (tracked.length === 0 && untracked.length === 0) {
      return { base, mode: "empty", changes: [] };
    }
    if (!shared || untracked.length > 1200) return null;
    const extra = [];
    for (const file of untracked) {
      const info = lstatSync(resolve(cwd, file));
      if (!info.isFile()) return null;
      const mode = (info.mode & 0o111) === 0 ? "100644" : "100755";
      extra.push(`:000000 ${mode} 0000000 0000000 A\0${file}\0`);
    }
    const changes = shared.parseChanges(Buffer.concat([tracked, Buffer.from(extra.join(""))]));
    return { base, mode: shared.classify(changes).mode, changes };
  } catch {
    return null;
  }
}

function changedRustPairs(inventory) {
  if (!inventory) throw new Error("main comparison base unavailable");
  const { base, changes } = inventory;
  const rustChanges = changes.filter(({ path }) => path.endsWith(".rs"));
  if (rustChanges.length > 64) throw new Error("source review budget exceeded");
  return rustChanges.map(({ path, oldMode, newMode }) => {
    const before =
      oldMode === "000000"
        ? undefined
        : execFileSync("git", ["show", `${base}:${path}`], {
            encoding: "utf8",
            maxBuffer: MAX_SOURCE_BYTES,
            stdio: ["ignore", "pipe", "pipe"],
          });
    let after;
    if (newMode !== "000000") {
      const stat = lstatSync(path);
      if (!stat.isFile() || stat.size > MAX_SOURCE_BYTES) {
        throw new Error(`Unsupported source file: ${path}`);
      }
      after = readFileSync(path, "utf8");
    }
    return { path, base: before, head: after };
  });
}

async function main() {
  const warn = (entry) =>
    console.warn(entry.message, entry.testLineDelta ?? "", entry.testCountDelta ?? "");
  let shared;
  try {
    shared = await loadSharedPrecheck();
  } catch {
    warn({
      message: "Pinned PR precheck unavailable; test growth NotRun, scope falls back to full.",
    });
  }
  const inventory = localChangeInventory(shared);
  if (inventory?.mode === "blocked") {
    if (inventory.reason === "split-index") {
      throw new Error(
        `Staged and working copies differ: ${inventory.conflicts[0]}. Stage the intended bytes or unstage that path before retrying preflight.`,
      );
    }
    if (inventory.reason === "recreated-deletion") {
      throw new Error(
        `A file deleted relative to main is present locally: ${inventory.conflicts[0]}. Resolve the local copy before retrying preflight.`,
      );
    }
    throw new Error("Cannot verify the index and working copy without a readable Git checkout.");
  }
  const files = inventory?.changes.map(({ path }) => path);
  let metadata;
  if (inventory?.mode === "adaptive") {
    try {
      metadata = JSON.parse(
        runText("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"]),
      );
    } catch {
      // No trusted graph means workspace checks rather than a silent skip.
    }
  }
  const scope =
    inventory?.mode === "empty"
      ? { mode: "skip", needLfs: false }
      : scopeForChanges({ mode: inventory?.mode ?? "full", files, metadata });
  if (process.argv.includes("--plan") || process.argv.includes("--dry-run")) {
    console.log(JSON.stringify({ scope, commands: localCommands(scope) }, null, 2));
    return;
  }
  preflight({
    scope,
    analyze: shared?.analyzeDiff,
    sources: () => changedRustPairs(inventory),
    warn,
    listLfs: () => runText("git", ["lfs", "ls-files"]),
    runCommand: (program, args) => execFileSync(program, args, { stdio: "inherit" }),
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  await main();
}
