import assert from "node:assert/strict";
import test from "node:test";
import * as observedProof from "../../.ci-shared/ruviform/ci/provenance/full-ci.mjs";
import { assessPackedInventory, packedInventory } from "./packed-proof.mjs";

const step = (name, conclusion = "success") => ({ name, status: "completed", conclusion });
const fixture = (observer, attempt = 1) => [
  ...packedInventory.requiredJobs.map((name) => ({
    name,
    status: "completed",
    conclusion: "success",
    run_attempt: attempt,
    steps: [
      step(packedInventory.checkoutStep),
      ...packedInventory.markers.filter((mark) => mark.job === name).map((mark) => step(mark.step)),
    ],
  })),
  ...(observer ? [observer] : []),
];
const mac = (conclusion, attempt = 1, steps = [step(packedInventory.checkoutStep)]) => ({
  name: packedInventory.observedJob,
  status: "completed",
  conclusion,
  run_attempt: attempt,
  steps,
});
const pass = (jobs, conclusion = "success", attempt = 1) =>
  assessPackedInventory({ conclusion, attempt }, jobs, observedProof);

test("packed required jobs can verify with macOS successful, skipped, cancelled, or absent in green CI", () => {
  for (const [row, expected] of [
    [mac("success"), "success"],
    [mac("skipped"), "skipped"],
    [mac("success", 1, [step("inner bench", "failure")]), "failure"],
    [mac("cancelled"), "cancelled"],
    [null, "missing"],
  ]) {
    const result = pass(fixture(row));
    assert.equal(result.outcome, "verified");
    assert.equal(result.observedLeg.conclusion, expected);
    assert.equal(result.realGui, "not_run");
  }
});

test("only current-attempt observed failure or timeout proves why a red aggregate may verify", () => {
  for (const [row, expected] of [
    [mac("failure"), "verified"],
    [mac("timed_out"), "verified"],
    [mac("success", 1, [step("inner bench", "failure")]), "failure"],
    [mac("cancelled"), "failure"],
    [mac("abandoned"), "failure"],
    [mac("skipped"), "failure"],
    [null, "failure"],
  ])
    assert.equal(pass(fixture(row), "failure").outcome, expected);
  assert.equal(pass(fixture(mac("failure"), 2), "failure", 2).outcome, "failure");
  assert.equal(pass(fixture(mac("failure")), "cancelled").outcome, "failure");
});

test("missing or duplicated markers, required errors, and unknown lanes remain blocking", () => {
  for (const mark of [
    packedInventory.checkoutStep,
    "Run packed verification",
    "Check repository hygiene",
    "Record real-GUI gate as not run",
  ]) {
    const missing = fixture(mac("failure"));
    missing[0].steps = missing[0].steps.filter((s) => s.name !== mark);
    assert.equal(pass(missing, "failure").outcome, "failure", mark);
  }
  const duplicated = fixture();
  duplicated[1].steps.push(step("Run packed verification"));
  assert.equal(pass(duplicated).outcome, "failure");

  const failedLinux = fixture(mac("failure"));
  failedLinux[0].steps.push(step("Test GPUI feature", "failure"));
  assert.equal(pass(failedLinux, "failure").outcome, "failure");
  assert.equal(pass(fixture().slice(0, 1)).outcome, "failure");
  assert.equal(pass([...fixture(), { ...mac("success"), name: "other mac" }]).outcome, "failure");
});

test("packed verification never assumes a missing upstream observer", () => {
  const verdict = assessPackedInventory({ conclusion: "success", attempt: 1 }, fixture());
  assert.equal(verdict.outcome, "unverified");
});
