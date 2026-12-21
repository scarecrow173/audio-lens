import assert from "node:assert/strict";
import test from "node:test";
import * as daily from "../../.ci-shared/ruviform/ci/daily/decide.mjs";
import * as observedProof from "../../.ci-shared/ruviform/ci/provenance/full-ci.mjs";
import { withDailyProof } from "./adapters.mjs";
import { packedInventory } from "./packed-proof.mjs";
import { assessFullCiRun, createJobReader, readFullCiAttempt } from "./proof.mjs";

const repo = "scarecrow173/audio-lens";
const sha = "a".repeat(40);
const [linux, windows] = packedInventory.requiredJobs;
const macOS = packedInventory.observedJob;
const names = [linux, windows, macOS];
const step = (name, number) => ({ name, number, status: "completed", conclusion: "success" });
const branch = "main";
const run = { id: 404, attempt: 3, sha, branch, conclusion: "success" };
const row = (name, attempt, conclusion = "success", omitCheckout = false) => ({
  id: attempt * 10 + names.indexOf(name),
  name,
  run_id: run.id,
  head_sha: sha,
  run_attempt: attempt,
  status: "completed",
  conclusion,
  steps: omitCheckout
    ? []
    : [
        step(packedInventory.checkoutStep, 1),
        ...packedInventory.markers
          .filter((entry) => entry.job === name)
          .map((entry, i) => step(entry.step, i + 2)),
      ],
});
const raw = {
  id: run.id,
  run_attempt: 3,
  status: "completed",
  conclusion: "success",
  event: "workflow_dispatch",
  name: "ci",
  path: ".github/workflows/ci.yml",
  head_repository: { full_name: repo },
  head_sha: sha,
  head_branch: branch,
  created_at: "2026-12-20T20:00:00Z",
  updated_at: "2026-12-20T20:03:00Z",
  actor: { login: "fixture" },
  triggering_actor: { login: "fixture" },
};
const api = (exact, all) => async (path) => {
  if (!path.includes("/jobs")) return raw;
  const jobs = path.includes("filter=all") ? all : exact;
  return { total_count: jobs.length, jobs };
};
const cfg = {
  mainRef: branch,
  workflow: "ci.yml",
  proofSource: "validated-client",
  maxAutoDispatches: 2,
  maxPages: 4,
  maxRechecks: 2,
  dryRun: true,
  repo,
  now: () => "2026-12-20T20:04:00Z",
};
const runDaily = async (request) => {
  const original = daily.createFixtureClient({ refReads: [sha], runs: [raw] });
  const client = withDailyProof(original, {
    cfg,
    decide: daily.decide,
    observations: new Map(),
    observedProof,
    read: createJobReader({ repo, request, observedProof }),
  });
  return daily.execute({ ...cfg, client });
};

test("v7 marker-containing and markerless partial reruns cannot normalize missing attempt2 into verified", async () => {
  const first = names.map((name) => row(name, 1));
  const failedSecond = [row(windows, 2, "failure")];
  const successfulSecond = [row(windows, 2)];
  for (const exact of [[row(linux, 3)], [row(macOS, 3, "skipped", true)]]) {
    const completeFailure = api(exact, [...first, ...failedSecond, ...exact]);
    const gapped = api(exact, [...first, ...exact]);
    const contiguousSuccess = api(exact, [...first, ...successfulSecond, ...exact]);

    assert.equal(
      assessFullCiRun(run, await readFullCiAttempt(completeFailure, repo, run), observedProof)
        .outcome,
      "failure",
    );
    assert.notEqual((await runDaily(completeFailure)).outcome, "skip-verified");

    await assert.rejects(
      readFullCiAttempt(gapped, repo, run),
      /history omitted a recorded attempt/,
    );
    assert.equal((await runDaily(gapped)).outcome, "error");

    assert.equal(
      assessFullCiRun(run, await readFullCiAttempt(contiguousSuccess, repo, run), observedProof)
        .outcome,
      "verified",
    );
    assert.equal((await runDaily(contiguousSuccess)).outcome, "skip-verified");
  }
});
