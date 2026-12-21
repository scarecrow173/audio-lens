const linux = "verify (ubuntu-latest)";
const windows = "verify (windows-latest)";
const observed = "verify-macos";
const checkout = "Verify actual checkout SHA (v7)";
const packed = "Run packed verification";
const unexpectedFailure = new Set(["failure", "timed_out", "startup_failure", "cancelled"]);

export const packedInventory = Object.freeze({
  generation: "v7",
  checkoutStep: checkout,
  requiredJobs: [linux, windows],
  observedJob: observed,
  markers: [
    { job: linux, step: packed },
    { job: linux, step: "Check repository hygiene" },
    { job: linux, step: "Record real-GUI gate as not run" },
    { job: windows, step: packed },
  ],
});

function passedExactly(job, name) {
  const records = job.steps.filter((step) => step?.name === name);
  return (
    records.length === 1 && records[0].status === "completed" && records[0].conclusion === "success"
  );
}

// Admission (sha/run/status, full pagination, exact vs all-attempt comparison,
// generation-marker collision checks) must precede this pure v7 evaluator.
export function assessPackedInventory(run, rows, observedProof) {
  const { assessObservedLeg, observedLegExplainsWorkflowFailure } = observedProof ?? {};
  if (
    typeof assessObservedLeg !== "function" ||
    typeof observedLegExplainsWorkflowFailure !== "function"
  ) {
    return {
      outcome: "unverified",
      schema: "v7",
      jobs: [],
      reasons: ["Packed Full CI needs the pinned observed-leg evidence reader"],
    };
  }
  const latest = new Map();
  const reasons = [];
  for (const row of rows) {
    const prior = latest.get(row.name);
    if (row.run_attempt > run.attempt || row.run_attempt === prior?.run_attempt) {
      reasons.push(`ambiguous lane attempts: ${row.name}`);
    }
    if (!prior || row.run_attempt > prior.run_attempt) latest.set(row.name, row);
  }
  const jobs = [...latest.values()];
  const observedLeg = assessObservedLeg(jobs, { name: observed, checkoutStep: checkout });
  const plan = [linux, windows, observed];
  for (const job of jobs) {
    if (!plan.includes(job.name)) reasons.push(`${job.name}: unexpected packed lane`);
  }
  for (const name of packedInventory.requiredJobs) {
    const job = latest.get(name);
    if (job?.status !== "completed" || job.conclusion !== "success") {
      reasons.push(`${name}: required lane did not succeed`);
      continue;
    }
    const marks = [
      checkout,
      ...packedInventory.markers.filter((mark) => mark.job === name).map((mark) => mark.step),
    ];
    for (const mark of marks) {
      if (!passedExactly(job, mark)) reasons.push(`${name}: missing successful marker ${mark}`);
    }
    if (job.steps.some((step) => unexpectedFailure.has(step?.conclusion))) {
      reasons.push(`${name}: failed step`);
    }
  }
  if (
    run.conclusion !== "success" &&
    !(run.conclusion === "failure" && observedLegExplainsWorkflowFailure(observedLeg, run.attempt))
  ) {
    reasons.push(`unexplained workflow conclusion: ${run.conclusion}`);
  }
  return {
    outcome: reasons.length ? "failure" : "verified",
    schema: "v7",
    reasons,
    jobs,
    realGui: "not_run",
    observedLeg,
    rawConclusion: run.conclusion,
  };
}
