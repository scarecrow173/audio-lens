import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { packedInventory } from "./packed-proof.mjs";
import {
  assessFullCiRun,
  CHECKOUT_STEP,
  FULL_CI_JOBS,
  GUI_NOT_RUN_JOB,
  GUI_NOT_RUN_STEP,
  HYGIENE_JOB,
  HYGIENE_STEP,
  LEGACY_HYGIENE_JOB,
  PREVIOUS_CHECKOUT_STEP,
  readFullCiAttempt,
  V2_CHECKOUT_STEP,
  V3_CHECKOUT_STEP,
  V4_CHECKOUT_STEP,
  V5_CHECKOUT_STEP,
} from "./proof.mjs";

const SHA = "a".repeat(40);
const RUN = { id: 100, attempt: 1, branch: "main", sha: SHA, conclusion: "success" };
const step = (name) => ({ name, status: "completed", conclusion: "success", number: 1 });
const retiredUi = ["ubuntu-latest", "windows-latest", "macos-latest"].map(
  (os) => `ui-verify (${os})`,
);
const jobRows = (run = RUN, schema = "v6") => {
  const v5 = [LEGACY_HYGIENE_JOB, ...FULL_CI_JOBS];
  const v4 = [...v5, "ruviform-access"];
  const v3 = [...v4, ...retiredUi];
  const legacy = ["expected-sha", ...v3, "gui-real"];
  const names = { v6: FULL_CI_JOBS, v5, v4, v3, v2: legacy, v1: [...legacy, "summary"] }[schema];
  const checkout = {
    v1: PREVIOUS_CHECKOUT_STEP,
    v2: V2_CHECKOUT_STEP,
    v3: V3_CHECKOUT_STEP,
    v4: V4_CHECKOUT_STEP,
    v5: V5_CHECKOUT_STEP,
    v6: CHECKOUT_STEP,
  }[schema];
  return names.map((name, n) => ({
    name,
    id: 1000 * run.attempt + n + 1,
    run_id: run.id,
    run_attempt: run.attempt,
    head_sha: run.sha,
    status: "completed",
    conclusion: "success",
    steps: [
      ...(name === "expected-sha" || v5.includes(name) || retiredUi.includes(name)
        ? [step(checkout)]
        : []),
      ...(schema === "v6" && name === HYGIENE_JOB ? [step(HYGIENE_STEP)] : []),
      ...(name === (["v3", "v4", "v5", "v6"].includes(schema) ? GUI_NOT_RUN_JOB : "gui-real")
        ? [step(GUI_NOT_RUN_STEP)]
        : []),
    ],
  }));
};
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
  const masked = run(
    workflow.replace(
      "Run packed verification",
      "Run packed verification\n        continue-on-error: true",
    ),
  );
  assert.equal(masked.status, 1);
  assert.match(masked.stderr, /packed verification.*must be unconditional/);
  const wrongPath = run(workflow.replace("cargo-timing-*.html", "cargo-timing.json"));
  assert.equal(wrongPath.status, 1);
  assert.match(wrongPath.stderr, /Cargo timings/);
  const withoutTimeout = run(workflow.replace("    timeout-minutes: 25", ""));
  assert.equal(withoutTimeout.status, 1);
  assert.match(
    withoutTimeout.stderr,
    /Linux and Windows verification must time out after 25 minutes/,
  );
  const replacements = [
    [/verify-checkout@a48f77b2d52321713454f1263595dcd716e7af11/, "verify-checkout@main"],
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
    ["if: always() && runner.os == 'Linux'", "if: always()"],
    ["Record real-GUI gate as not run", "Unknown GUI status"],
  ]) {
    const result = run(workflow.replace(before, after));
    assert.equal(result.status, 1);
    assert.match(result.stderr, /explicit NotRun marker/);
  }
  for (const [before, after] of [
    ["Check repository hygiene", "Rename hygiene"],
    ["prek run --all-files", "prek run"],
    ["--ignored=matching", "--ignored=no"],
    ["git lfs pull", "git lfs version"],
    ["if: " + "$" + "{{ runner.os == 'Linux' }}", "if: false"],
    ["lfs: " + "$" + "{{ runner.os != 'Linux' }}", "lfs: true"],
  ]) {
    const result = run(workflow.replace(before, after));
    assert.equal(result.status, 1);
    assert.match(result.stderr, /full hygiene must pass/);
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
  assert.equal(FULL_CI_JOBS.length, 6);
  assert.equal(assessFullCiRun(RUN, jobs).outcome, "verified");
  assert.equal(assessFullCiRun(RUN, jobs).realGui, "not_run");
  for (const conclusion of ["failure", "skipped", "cancelled", "abandoned"]) {
    const bad = jobRows();
    bad.find((j) => j.name === required).conclusion = conclusion;
    assert.equal(assessFullCiRun(RUN, bad).outcome, "failure");
  }
  for (const name of [required, GUI_NOT_RUN_JOB, HYGIENE_JOB]) {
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
  const v2 = jobRows(RUN, "v2");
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

test("current complete rerun does not look for the removed job; v1 partial rerun waits for its historical summary", async () => {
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

test("v3–v6 require both the Linux GPUI checkout proof and explicit GUI NotRun, never a retired job", () => {
  for (const schema of ["v1", "v2", "v3", "v4", "v5", "v6"]) {
    const rows = jobRows(RUN, schema);
    const markers = ["v3", "v4", "v5", "v6"].includes(schema)
      ? [
          { v6: CHECKOUT_STEP, v5: V5_CHECKOUT_STEP, v4: V4_CHECKOUT_STEP, v3: V3_CHECKOUT_STEP }[
            schema
          ],
          GUI_NOT_RUN_STEP,
        ]
      : [GUI_NOT_RUN_STEP];
    for (const marker of markers) {
      const bad = structuredClone(rows);
      const lane = bad.find(
        (row) =>
          row.name === (["v3", "v4", "v5", "v6"].includes(schema) ? GUI_NOT_RUN_JOB : "gui-real"),
      );
      lane.steps = lane.steps.filter((s) => s.name !== marker);
      assert.equal(assessFullCiRun(RUN, bad).outcome, "failure", schema + marker);
      for (const conclusion of ["skipped", "failure"]) {
        lane.steps.push({ ...step(marker), conclusion });
        assert.equal(assessFullCiRun(RUN, bad).outcome, "failure");
        lane.steps.pop();
      }
      lane.steps.push(step(marker), step(marker));
      assert.equal(assessFullCiRun(RUN, bad).outcome, "failure");
    }
  }
  const v3 = jobRows();
  for (const name of ["expected-sha", "gui-real"])
    assert.equal(assessFullCiRun(RUN, [...v3, { ...v3[0], name }]).outcome, "failure");
  const mixed = jobRows();
  mixed[1].steps.push(step(V2_CHECKOUT_STEP));
  assert.equal(assessFullCiRun(RUN, mixed).schema, "mixed");
});

test("Tracker and Daily use the same current and historical inventories and proof markers", () => {
  const profile = JSON.parse(
    readFileSync(new URL("../../.github/ci/track-ci-profile.json", import.meta.url)),
  );
  assert.equal(profile.checkoutStep, CHECKOUT_STEP);
  assert.deepEqual(new Set(profile.requiredJobs), new Set(FULL_CI_JOBS));
  assert.deepEqual(profile.observedCheckoutInventory, {
    generation: packedInventory.generation,
    checkoutStep: packedInventory.checkoutStep,
    requiredJobs: [...packedInventory.requiredJobs],
    observedJob: packedInventory.observedJob,
    markers: packedInventory.markers.map((marker) => ({ ...marker })),
  });
  for (const version of ["v1", "v2", "v3", "v4", "v5", "v6"]) {
    const era = profile.generations.eras.find((era) => era.id === version);
    const jobs = jobRows(RUN, version);
    assert.deepEqual(new Set(era.requiredJobs), new Set(jobs.map((j) => j.name)));
    const expected = jobs.flatMap((j) => j.steps.map((s) => ({ job: j.name, step: s.name })));
    assert.deepEqual(
      era.markers.map((m) => JSON.stringify(m)).sort(),
      expected.map((m) => JSON.stringify(m)).sort(),
    );
  }
});

test("v3 requires the retired TS lanes including checkout proof; v4 rejects them and mixed histories", () => {
  const previous = jobRows(RUN, "v3");
  const current = jobRows(RUN, "v4");
  assert.equal(assessFullCiRun(RUN, previous).outcome, "verified");
  for (const name of retiredUi) {
    assert.equal(
      assessFullCiRun(
        RUN,
        previous.filter((j) => j.name !== name),
      ).outcome,
      "failure",
    );
    assert.equal(
      assessFullCiRun(
        RUN,
        previous.map((j) => (j.name === name ? { ...j, steps: [] } : j)),
      ).outcome,
      "failure",
    );
    assert.equal(assessFullCiRun(RUN, [...current, { ...current[0], name }]).outcome, "failure");
  }
  const rerun = { ...RUN, attempt: 2 };
  const partial = jobRows(rerun).filter((j) => j.name === GUI_NOT_RUN_JOB);
  assert.equal(assessFullCiRun(rerun, [...previous, ...partial]).schema, "mixed");
});

test("v4 requires the historical status-only access job; v5 rejects it and mixed retries", () => {
  const old = jobRows(RUN, "v4"),
    current = jobRows(RUN, "v5");
  const access = old.find((j) => j.name === "ruviform-access");
  assert.deepEqual(access.steps, []);
  assert.equal(assessFullCiRun(RUN, old).outcome, "verified");
  assert.equal(
    assessFullCiRun(
      RUN,
      old.filter((j) => j !== access),
    ).outcome,
    "failure",
  );
  for (const conclusion of ["failure", "cancelled", "skipped"]) {
    assert.equal(
      assessFullCiRun(
        RUN,
        old.map((j) => (j === access ? { ...j, conclusion } : j)),
      ).outcome,
      "failure",
    );
  }
  assert.equal(assessFullCiRun(RUN, [...current, access]).outcome, "failure");
  const retry = { ...RUN, attempt: 2 };
  assert.equal(assessFullCiRun(retry, [...old, jobRows(retry)[0]]).schema, "mixed");
});

test("v5 requires the standalone hygiene job; v6 requires its explicit Linux verify step", () => {
  const old = jobRows(RUN, "v5");
  const legacyHygiene = old.find((job) => job.name === LEGACY_HYGIENE_JOB);
  assert.equal(assessFullCiRun(RUN, old).outcome, "verified");
  assert.equal(
    assessFullCiRun(
      RUN,
      old.filter((job) => job !== legacyHygiene),
    ).outcome,
    "failure",
  );
  const current = jobRows();
  assert.equal(assessFullCiRun(RUN, current).outcome, "verified");
  assert.equal(
    assessFullCiRun(RUN, [
      ...current,
      {
        ...legacyHygiene,
        steps: [step(CHECKOUT_STEP)],
      },
    ]).outcome,
    "failure",
  );

  for (const conclusion of ["skipped", "failure", "cancelled", "neutral"]) {
    const bad = jobRows();
    bad
      .find((job) => job.name === HYGIENE_JOB)
      .steps.find((s) => s.name === HYGIENE_STEP).conclusion = conclusion;
    assert.equal(assessFullCiRun(RUN, bad).outcome, "failure");
  }

  const runner = current.find((job) => job.name === HYGIENE_JOB);
  runner.steps.push(step(HYGIENE_STEP));
  assert.equal(assessFullCiRun(RUN, current).outcome, "failure");
  runner.steps = runner.steps.filter((s) => s.name !== HYGIENE_STEP);
  assert.equal(assessFullCiRun(RUN, current).outcome, "failure");
  current.find((job) => job.name === "verify (windows-latest)").steps.push(step(HYGIENE_STEP));
  assert.equal(assessFullCiRun(RUN, current).outcome, "failure");

  const retry = { ...RUN, attempt: 2 };
  assert.equal(assessFullCiRun(retry, [...old, jobRows(retry)[0]]).schema, "mixed");
});
