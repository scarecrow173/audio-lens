import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  assessFullCiRun,
  CHECKOUT_JOBS,
  CHECKOUT_STEP,
  FULL_CI_JOBS,
  GUI_NOT_RUN_STEP,
  readFullCiAttempt,
} from "./proof.mjs";

const SHA = "a".repeat(40);
const RUN = { id: 100, attempt: 1, branch: "main", sha: SHA, conclusion: "success" };
const step = (name) => ({ name, status: "completed", conclusion: "success", number: 1 });
const jobRows = (run = RUN) =>
  FULL_CI_JOBS.map((name, n) => ({
    name,
    id: 1000 * run.attempt + n + 1,
    run_id: run.id,
    run_attempt: run.attempt,
    head_sha: run.sha,
    status: "completed",
    conclusion: "success",
    steps: CHECKOUT_JOBS.includes(name)
      ? [step(CHECKOUT_STEP)]
      : name === "gui-real"
        ? [step(GUI_NOT_RUN_STEP)]
        : [],
  }));
const required = "gpui-verify (macos-latest)";
const apiRun = (r) => ({
  id: r.id,
  run_attempt: r.attempt,
  head_sha: r.sha,
  status: "completed",
  conclusion: r.conclusion,
  head_branch: "main",
  path: ".github/workflows/ci.yml",
  head_repository: { full_name: "test/repo" },
});
const page = (jobs) => ({ total_count: jobs.length, jobs });

test("actual git HEAD matches mandatory event and expected SHAs", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "al-ci-sha-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd: dir, encoding: "utf8" }).trim();
  git("init", "-q");
  git(
    "-c",
    "user.name=Fixture",
    "-c",
    "user.email=fixture@example.invalid",
    "commit",
    "--allow-empty",
    "-qm",
    "candidate",
  );
  const head = git("rev-parse", "HEAD");
  const cmd = fileURLToPath(new URL("./check-checkout.sh", import.meta.url));
  const run = (event, expected) =>
    spawnSync("bash", [cmd], {
      cwd: dir,
      env: { ...process.env, CI_EVENT_SHA: event, CI_EXPECTED_SHA: expected },
      encoding: "utf8",
    });
  assert.equal(run(head, head).status, 0);
  for (const [a, b] of [
    [head, ""],
    ["", head],
    [head, SHA],
    [SHA, head],
    [head, "not-a-sha"],
  ]) {
    assert.equal(run(a, b).status, 1);
  }
});

test("Full CI is proof for three OS, not real GUI; compatibility aggregate alone never verifies", () => {
  const jobs = jobRows();
  assert.equal(FULL_CI_JOBS.length, 14);
  assert.equal(assessFullCiRun(RUN, jobs).outcome, "verified");
  assert.equal(assessFullCiRun(RUN, jobs).realGui, "not_run");
  for (const conclusion of ["failure", "skipped", "cancelled", "abandoned"]) {
    const bad = jobRows();
    bad.find((j) => j.name === required).conclusion = conclusion;
    assert.equal(assessFullCiRun(RUN, bad).outcome, "failure");
  }
  for (const name of [required, "gui-real", "expected-sha", "ruviform-access"]) {
    assert.equal(
      assessFullCiRun(
        RUN,
        jobs.filter((j) => j.name !== name),
      ).outcome,
      "failure",
    );
  }
  jobs.find((j) => j.name === required).steps[0].conclusion = "skipped";
  assert.equal(assessFullCiRun(RUN, jobs).outcome, "failure");
  const legacy = jobRows().map((j) => ({ ...j, steps: [] }));
  legacy.push({ name: "ci-summary", conclusion: "success", steps: [] });
  assert.equal(assessFullCiRun(RUN, legacy).outcome, "legacy-unverified");
  legacy.at(-1).steps = [step("Enforce fail-closed gate")];
  legacy.find((j) => j.name === "expected-sha").steps = [
    step("Verify checked-out revision matches expected_sha"),
  ];
  assert.equal(assessFullCiRun(RUN, legacy).outcome, "legacy");
  legacy.find((j) => j.name === required).conclusion = "cancelled";
  assert.equal(assessFullCiRun(RUN, legacy).outcome, "legacy-unverified");
});

test("partial rerun requires agreeing exact and all-attempt views", async () => {
  const run = { ...RUN, attempt: 2 };
  const previous = jobRows(),
    exact = jobRows(run).filter((job) => job.name === required);
  previous.find((j) => j.name === required).conclusion = "failure";
  const request = (all) => async (path) =>
    path.endsWith("/100") ? apiRun(run) : page(path.includes("filter=all") ? all : exact);
  const result = await readFullCiAttempt(request([...previous, ...exact]), "test/repo", run);
  assert.equal(assessFullCiRun(run, result).outcome, "verified");
  await assert.rejects(
    readFullCiAttempt(
      request([...previous, { ...exact[0], conclusion: "failure" }]),
      "test/repo",
      run,
    ),
    /disagree/,
  );
});

test("incomplete, wrong-SHA, wrong-attempt, changed-run and failed API evidence do not validate", async () => {
  const jobs = jobRows();
  for (const bad of [
    { ...page(jobs), total_count: jobs.length + 1 },
    page([{ ...jobs[0], head_sha: "b".repeat(40) }, ...jobs.slice(1)]),
    page([{ ...jobs[0], run_attempt: 2 }, ...jobs.slice(1)]),
    page([{ ...jobs[0], run_id: 99 }, ...jobs.slice(1)]),
    page([jobs[1], ...jobs.slice(1)]),
  ]) {
    await assert.rejects(readFullCiAttempt(async () => bad, "test/repo", RUN));
  }
  await assert.rejects(
    readFullCiAttempt(
      async (path) => (path.endsWith("/100") ? apiRun({ ...RUN, attempt: 2 }) : page(jobs)),
      "test/repo",
      RUN,
    ),
    /changed/,
  );
  await assert.rejects(
    readFullCiAttempt(
      async () => {
        throw new Error("HTTP 429");
      },
      "test/repo",
      RUN,
    ),
    /429/,
  );
});
