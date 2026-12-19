import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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
  PREVIOUS_CHECKOUT_STEP,
  readFullCiAttempt,
} from "./proof.mjs";

const SHA = "a".repeat(40);
const RUN = { id: 100, attempt: 1, branch: "main", sha: SHA, conclusion: "success" };
const step = (name) => ({ name, status: "completed", conclusion: "success", number: 1 });
const jobRows = (run = RUN, schema = "v2") =>
  (schema === "v2" ? FULL_CI_JOBS : [...FULL_CI_JOBS, "summary"]).map((name, n) => ({
    name,
    id: 1000 * run.attempt + n + 1,
    run_id: run.id,
    run_attempt: run.attempt,
    head_sha: run.sha,
    status: "completed",
    conclusion: "success",
    steps: CHECKOUT_JOBS.includes(name)
      ? [step(schema === "v2" ? CHECKOUT_STEP : PREVIOUS_CHECKOUT_STEP)]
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

test("each checkout gate uses the fixed shared action and strict proof inputs", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "al-ci-sha-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
  const check = fileURLToPath(new URL("../check-ci-workflow.mjs", import.meta.url));
  const workflow = read("../../.github/workflows/ci.yml");
  const fixture = join(dir, "workflow.yml");
  const run = (yaml) => {
    writeFileSync(fixture, yaml);
    return spawnSync(process.execPath, [check, fixture], { encoding: "utf8" });
  };
  assert.equal(run(workflow).status, 0);
  const replacements = [
    [/@5ba588fb775872704349a9bc9fa64fa353f0e487/, "@main"],
    [/expected-required: 'false'/, "expected-required: 'true'"],
    [/expected-sha: \$\{\{ inputs\.expected_sha \}\}/, "expected-sha: ''"],
    [/event-sha: \$\{\{ github\.sha \}\}/, "event-sha: ''"],
    [/expected-required: 'false'/, "expected-required: 'false'\n        if: false"],
  ];
  for (const [pattern, replacement] of replacements) {
    const result = run(workflow.replace(pattern, replacement));
    assert.equal(result.status, 1);
    assert.match(result.stderr, /unconditional SHA proof/);
  }
  for (const [before, after] of [
    ["required: false", "required: true"],
    ["type: string", "type: boolean"],
    ["type: string", "type: string\n        default: main"],
    ["required: false", "required: true\n      other_input:\n        required: false"],
    ["      expected_sha:", "      other_input:"],
  ]) {
    const result = run(workflow.replace(before, after));
    assert.equal(result.status, 1);
    assert.match(result.stderr, /expected_sha must be an optional string/);
  }
});

test("Full CI is proof for three OS, not real GUI; compatibility aggregate alone never verifies", () => {
  const jobs = jobRows();
  assert.equal(FULL_CI_JOBS.length, 13);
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
  const legacy = jobRows(RUN, "v1").map((j) => ({ ...j, steps: [] }));
  legacy.push({ name: "ci-summary", conclusion: "success", steps: [] });
  assert.equal(assessFullCiRun(RUN, legacy).outcome, "legacy-unverified");
  legacy.at(-1).steps = [step("Enforce fail-closed gate")];
  legacy.find((j) => j.name === "expected-sha").steps = [
    step("Verify checked-out revision matches expected_sha"),
  ];
  assert.equal(assessFullCiRun(RUN, legacy).outcome, "legacy");
  assert.equal(assessFullCiRun(RUN, legacy).schema, "v0");
  assert.equal(
    assessFullCiRun(
      RUN,
      legacy.filter((j) => j.name !== "summary"),
    ).outcome,
    "legacy-unverified",
  );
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

test("v1 and v2 remain distinct; mixed steps, resurrected summaries and superficial green are rejected", () => {
  const v1 = jobRows(RUN, "v1");
  const v2 = jobRows();
  assert.equal(assessFullCiRun(RUN, v1).outcome, "verified");
  assert.equal(assessFullCiRun(RUN, v1).schema, "v1");
  assert.equal(assessFullCiRun(RUN, v2).schema, "v2");
  assert.match(
    assessFullCiRun(
      RUN,
      v1.filter((j) => j.name !== "summary"),
    ).reasons.join(";"),
    /summary: required job missing/,
  );
  const compat = v1.find((j) => j.name === "summary");
  assert.match(assessFullCiRun(RUN, [...v2, compat]).reasons.join(";"), /summary: unexpected job/);
  assert.equal(assessFullCiRun(RUN, [...v2, { ...compat, name: "ci-summary" }]).outcome, "failure");
  v2.find((j) => j.name === required).steps = [step(PREVIOUS_CHECKOUT_STEP)];
  assert.equal(assessFullCiRun(RUN, v2).schema, "mixed");
  assert.equal(assessFullCiRun(RUN, v2).outcome, "failure");
  const allSkipped = jobRows().map((j) => ({ ...j, steps: [], conclusion: "skipped" }));
  assert.equal(assessFullCiRun(RUN, allSkipped).outcome, "failure");
  const fakeGreen = jobRows().map((j) => ({ ...j, steps: [] }));
  assert.equal(assessFullCiRun(RUN, fakeGreen).outcome, "failure");
});

test("v2 complete rerun does not look for the removed job; v1 partial rerun waits for its historical summary", async () => {
  const run = { ...RUN, attempt: 2 };
  const queried = [];
  const exact = jobRows(run);
  const observed = await readFullCiAttempt(
    async (path) => {
      queried.push(path);
      if (path.includes("filter=all")) throw new Error("stale all-attempt data");
      return path.endsWith("/100") ? apiRun(run) : page(exact);
    },
    "test/repo",
    run,
  );
  assert.equal(queried.length, 2);
  assert.equal(assessFullCiRun(run, observed).outcome, "verified");

  const old = jobRows(RUN, "v1");
  const oldExact = jobRows(run, "v1").filter((j) => j.name !== "summary");
  const readRerun = (prior) =>
    readFullCiAttempt(
      async (path) =>
        path.endsWith("/100")
          ? apiRun(run)
          : page(path.includes("filter=all") ? [...prior, ...oldExact] : oldExact),
      "test/repo",
      run,
    );
  const historic = assessFullCiRun(run, await readRerun(old));
  assert.equal(historic.schema, "v1");
  assert.equal(historic.outcome, "verified");
  assert.equal(
    assessFullCiRun(run, await readRerun(old.filter((j) => j.name !== "summary"))).outcome,
    "failure",
  );
  assert.equal(assessFullCiRun(run, await readRerun(jobRows())).schema, "mixed");
});
