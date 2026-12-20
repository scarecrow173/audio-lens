import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const workflows = new URL("../../.github/workflows/", import.meta.url);
const checker = fileURLToPath(new URL("../check-ci-tracker-workflows.mjs", import.meta.url));
const tracker = readFileSync(new URL("ci-issue-tracker.yml", workflows), "utf8");

test("the unified Tracker is a branch-gated, SHA-pinned single writer", (t) => {
  const root = mkdtempSync(join(tmpdir(), "audio-lens-tracker-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const wf = join(root, ".github", "workflows");
  mkdirSync(wf, { recursive: true });
  writeFileSync(join(wf, "daily-ci.yml"), readFileSync(new URL("daily-ci.yml", workflows)));

  const run = (text) => {
    writeFileSync(join(wf, "ci-issue-tracker.yml"), text);
    return spawnSync(process.execPath, [checker, root], { encoding: "utf8" });
  };
  const baseline = run(tracker);
  assert.equal(baseline.status, 0, baseline.stderr);
  for (const [original, replacement] of [
    ["issues: write", "issues: read"],
    ["actions: read", "actions: write"],
    ["dry-run: 'false'", "dry-run: 'true'"],
    ["track-ci@", "track-ci@main # "],
    ["refs/heads/{0}", "{0}"],
    ["native-failure", "proof"],
    ["ci-issue-tracker-reconcile-report", "ci-issue-tracker-shadow-report"],
  ]) {
    assert.ok(tracker.includes(original), original);
    assert.equal(run(tracker.replace(original, replacement)).status, 1, original);
  }
  assert.equal(run(`${tracker}\n  legacy:\n    runs-on: ubuntu-latest\n`).status, 1);
});
