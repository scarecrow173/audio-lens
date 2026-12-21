import { assessPackedInventory, packedInventory } from "./packed-proof.mjs";

// This is used by the existing Daily and Tracker, not a new Actions job.
export const CHECKOUT_STEP = "Verify actual checkout SHA (v6)";
export const V5_CHECKOUT_STEP = "Verify actual checkout SHA (v5)";
export const V4_CHECKOUT_STEP = "Verify actual checkout SHA (v4)";
export const V3_CHECKOUT_STEP = "Verify actual checkout SHA (v3)";
export const V2_CHECKOUT_STEP = "Verify actual checkout SHA (v2)";
export const PREVIOUS_CHECKOUT_STEP = "Verify actual checkout SHA (v1)";
export const GUI_NOT_RUN_STEP = "Record real-GUI gate as not run";
export const HYGIENE_JOB = "verify (ubuntu-latest)";
export const HYGIENE_STEP = "Check repository hygiene";
export const LEGACY_HYGIENE_JOB = "hygiene";
const OPERATING_SYSTEMS = ["ubuntu-latest", "windows-latest", "macos-latest"];
export const CHECKOUT_JOBS = [
  ...["verify", "gpui-verify"].flatMap((lane) => OPERATING_SYSTEMS.map((os) => `${lane} (${os})`)),
];
export const FULL_CI_JOBS = [...CHECKOUT_JOBS];
const V5_JOBS = [LEGACY_HYGIENE_JOB, ...FULL_CI_JOBS];
const V4_JOBS = [...V5_JOBS, "ruviform-access"];
export const GUI_NOT_RUN_JOB = "gpui-verify (ubuntu-latest)";
const TS_JOBS = OPERATING_SYSTEMS.map((os) => `ui-verify (${os})`);
const V3_JOBS = [...V4_JOBS, ...TS_JOBS];
const V2_JOBS = ["expected-sha", ...V3_JOBS, "gui-real"];
const V1_JOBS = [...V2_JOBS, "summary"];
const V0_JOBS = [...V1_JOBS, "ci-summary"];
const SCHEMAS = {
  v0: { jobs: V0_JOBS, checkout: null },
  v1: { jobs: V1_JOBS, checkout: PREVIOUS_CHECKOUT_STEP },
  v2: { jobs: V2_JOBS, checkout: V2_CHECKOUT_STEP },
  v3: { jobs: V3_JOBS, checkout: V3_CHECKOUT_STEP },
  v4: { jobs: V4_JOBS, checkout: V4_CHECKOUT_STEP },
  v5: { jobs: V5_JOBS, checkout: V5_CHECKOUT_STEP },
  v6: { jobs: FULL_CI_JOBS, checkout: CHECKOUT_STEP },
  v7: { jobs: packedInventory.requiredJobs, checkout: packedInventory.checkoutStep },
};

function schemaOf(jobs) {
  const steps = new Set(jobs.flatMap((job) => job.steps.map((step) => step?.name)));
  const v0 = jobs.some((job) => job.name === "ci-summary");
  const v1 = steps.has(PREVIOUS_CHECKOUT_STEP);
  const v2 = steps.has(V2_CHECKOUT_STEP);
  const v3 = steps.has(V3_CHECKOUT_STEP);
  const v4 = steps.has(V4_CHECKOUT_STEP);
  const v5 = steps.has(V5_CHECKOUT_STEP);
  const v6 = steps.has(CHECKOUT_STEP);
  const v7 = steps.has(packedInventory.checkoutStep);
  if ([v0, v1, v2, v3, v4, v5, v6, v7].filter(Boolean).length > 1) return "mixed";
  if (v7) return "v7";
  return v6
    ? "v6"
    : v5
      ? "v5"
      : v4
        ? "v4"
        : v3
          ? "v3"
          : v2
            ? "v2"
            : v1
              ? "v1"
              : v0
                ? "v0"
                : "unknown";
}

const SHA_RE = /^[0-9a-f]{40}$/;
const PER_PAGE = 100;

function validId(id) {
  return Number.isSafeInteger(id) && id > 0;
}

function jobKey(job) {
  return `${job.run_attempt}:${job.name}`;
}

// Compare the same attempt via the attempt endpoint and the all-attempt
// list before accepting earlier, unaffected jobs of a partial rerun.
function sameJob(a, b) {
  const steps = (job) => job.steps.map((s) => [s?.name, s?.status, s?.conclusion, s?.number]);
  return (
    a != null &&
    a.id === b.id &&
    a.status === b.status &&
    a.conclusion === b.conclusion &&
    JSON.stringify(steps(a)) === JSON.stringify(steps(b))
  );
}

async function readJobs(requestPage, path) {
  const rows = [];
  const seen = new Set();
  let total = null;
  for (let page = 1; page <= 10; page++) {
    const response = await requestPage(
      `${path + (path.includes("?") ? "&" : "?")}per_page=${PER_PAGE}&page=${page}`,
    );
    if (
      !Array.isArray(response?.jobs) ||
      !Number.isSafeInteger(response.total_count) ||
      response.total_count < 0 ||
      (total != null && total !== response.total_count)
    ) {
      throw new Error("Full CI Jobs API response malformed or changed while paginating");
    }
    total = response.total_count;
    if (response.jobs.length !== Math.min(PER_PAGE, total - rows.length) || rows.length > total) {
      throw new Error("Full CI Jobs API returned an incomplete page");
    }
    for (const row of response.jobs) {
      if (!validId(row?.id) || seen.has(row.id))
        throw new Error("Full CI Jobs API job IDs are missing or duplicated");
      seen.add(row.id);
      rows.push(row);
    }
    if (rows.length === total) return rows;
  }
  throw new Error("Full CI Jobs API exceeded the pagination bound");
}

function verifyScope(rows, run, exactAttempt) {
  const keys = new Set();
  for (const job of rows) {
    if (
      job.run_id !== run.id ||
      job.head_sha !== run.sha ||
      !validId(job.run_attempt) ||
      job.run_attempt > run.attempt ||
      (exactAttempt && job.run_attempt !== run.attempt) ||
      typeof job.name !== "string" ||
      job.name.length === 0 ||
      job.status !== "completed" ||
      typeof job.conclusion !== "string" ||
      !Array.isArray(job.steps) ||
      keys.has(jobKey(job))
    ) {
      throw new Error(
        "Full CI job evidence is ambiguous or belongs to a different run, attempt or SHA",
      );
    }
    keys.add(jobKey(job));
  }
}

export async function readFullCiAttempt(requestPage, repo, run) {
  if (!validId(run.id) || !validId(run.attempt) || !SHA_RE.test(run.sha ?? "")) {
    throw new Error("Full CI run has no usable identity");
  }
  const path = `/repos/${repo}/actions/runs/${run.id}`;
  const exact = await readJobs(requestPage, `${path}/attempts/${run.attempt}/jobs`);
  verifyScope(exact, run, true);
  if (!exact.length) throw new Error("Full CI attempt has no visible jobs");
  let result = exact;
  const exactSchema = schemaOf(exact);
  const exactJobs = SCHEMAS[exactSchema]?.jobs;
  if (
    run.attempt > 1 &&
    (exactSchema === "v7" || !exactJobs?.every((name) => exact.some((j) => j.name === name)))
  ) {
    const all = await readJobs(requestPage, `${path}/jobs?filter=all`);
    verifyScope(all, run, false);
    const current = new Map(
      all.filter((j) => j.run_attempt === run.attempt).map((j) => [j.name, j]),
    );
    if (current.size !== exact.length || exact.some((j) => !sameJob(current.get(j.name), j))) {
      throw new Error("Full CI attempt and all-attempt views disagree");
    }
    if (schemaOf(all) === "v7") {
      const attempts = new Set(all.map((job) => job.run_attempt));
      for (let i = 1; i <= run.attempt; i++) {
        if (!attempts.has(i)) throw new Error("Packed Full CI history omitted a recorded attempt");
      }
    }
    result = all;
  }
  const currentRun = await requestPage(path);
  if (
    currentRun?.id !== run.id ||
    currentRun.run_attempt !== run.attempt ||
    currentRun.head_sha !== run.sha ||
    currentRun.status !== "completed" ||
    currentRun.conclusion !== run.conclusion ||
    currentRun.head_repository?.full_name !== repo ||
    currentRun.head_branch !== run.branch ||
    currentRun.path?.split("@")[0] !== ".github/workflows/ci.yml"
  ) {
    throw new Error("Full CI run changed while its attempt was being checked");
  }
  return result;
}

const stepPassed = (job, name) => {
  const matches = job.steps.filter((s) => s?.name === name);
  return (
    matches.length === 1 && matches[0].status === "completed" && matches[0].conclusion === "success"
  );
};

export function assessFullCiRun(run, rows, observedProof) {
  const latest = new Map();
  for (const job of rows) {
    const prior = latest.get(job.name);
    if (prior == null || job.run_attempt > prior.run_attempt) latest.set(job.name, job);
  }
  const jobs = [...latest.values()];
  // A run's workflow SHA cannot change between attempts. Inspect all
  // admitted attempts so a newer leg cannot hide a mixed-version record.
  const schema = schemaOf(rows);
  if (schema === "v7") return assessPackedInventory(run, rows, observedProof);
  const { jobs: required, checkout } = SCHEMAS[schema] ?? SCHEMAS.v6;
  if (schema === "v0" && run.conclusion === "success") {
    const oldSummary = latest.get("ci-summary");
    const oldExpected = latest.get("expected-sha");
    const historical =
      oldSummary.conclusion === "success" &&
      stepPassed(oldSummary, "Enforce fail-closed gate") &&
      oldExpected?.conclusion === "success" &&
      stepPassed(oldExpected, "Verify checked-out revision matches expected_sha") &&
      required.every((name) => latest.get(name)?.conclusion === "success") &&
      jobs.length === required.length;
    return {
      outcome: historical ? "legacy" : "legacy-unverified",
      schema,
      reasons: ["Legacy run has no per-lane checkout proof"],
      jobs,
    };
  }
  const reasons = [];
  if (schema === "mixed" || schema === "unknown") reasons.push(`Full CI proof schema: ${schema}`);
  for (const name of required) {
    const job = latest.get(name);
    if (!job) reasons.push(`${name}: required job missing`);
    else if (job.conclusion !== "success") reasons.push(`${name}: ${job.conclusion}`);
    else if (
      job.steps.some((s) => ["failure", "timed_out", "startup_failure"].includes(s?.conclusion))
    ) {
      reasons.push(`${name}: recorded step failure`);
    } else if (
      checkout &&
      (name === "expected-sha" || V5_JOBS.includes(name) || TS_JOBS.includes(name)) &&
      !stepPassed(job, checkout)
    ) {
      reasons.push(`${name}: actual checkout proof missing`);
    }
    if (
      job &&
      name === (["v3", "v4", "v5", "v6"].includes(schema) ? GUI_NOT_RUN_JOB : "gui-real") &&
      !stepPassed(job, GUI_NOT_RUN_STEP)
    ) {
      reasons.push(`${name}: NotRun marker missing`);
    }
    if (job && schema === "v6" && name === HYGIENE_JOB && !stepPassed(job, HYGIENE_STEP)) {
      reasons.push(`${name}: hygiene proof missing`);
    }
  }
  for (const job of jobs) {
    if (!required.includes(job.name)) {
      reasons.push(`${job.name}: unexpected job`);
    }
  }
  if (run.conclusion !== "success") reasons.push(`Workflow conclusion: ${run.conclusion}`);
  return {
    outcome: reasons.length ? "failure" : "verified",
    schema,
    reasons,
    jobs,
    realGui: "not_run",
  };
}

export function createJobReader({ repo, request, observedProof }) {
  const observed = new Map();
  return async (raw) => {
    if (
      raw.head_repository?.full_name !== repo ||
      raw.head_repository?.fork === true ||
      raw.head_branch !== "main" ||
      raw.path?.split("@")[0] !== ".github/workflows/ci.yml" ||
      raw.status !== "completed"
    )
      throw new Error("Untrusted Full CI run scope");
    const run = {
      id: raw.id,
      sha: raw.head_sha,
      attempt: raw.run_attempt,
      branch: raw.head_branch,
      conclusion: raw.conclusion,
    };
    const key = [run.id, run.attempt, run.sha, run.conclusion].join(":");
    if (!observed.has(key))
      observed.set(
        key,
        readFullCiAttempt(request, repo, run).then((jobs) =>
          assessFullCiRun(run, jobs, observedProof),
        ),
      );
    return observed.get(key);
  };
}

export function githubRead(repo, token, fetchImpl = fetch) {
  return async (path) => {
    if (!path.startsWith(`/repos/${repo}/actions/runs/`))
      throw new Error("Unexpected Full CI API path");
    const res = await fetchImpl(`https://api.github.com${path}`, {
      headers: {
        Authorization: `Bearer ${token}`,
        Accept: "application/vnd.github+json",
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "audio-lens-ci-proof",
      },
    });
    if (!res.ok) throw new Error(`Full CI Jobs API HTTP ${res.status}`);
    return res.json();
  };
}

export function verifiedRun(raw, result, observedProof) {
  if (result.outcome === "verified") {
    if (
      raw.conclusion === "failure" &&
      result.schema === "v7" &&
      observedProof?.observedLegExplainsWorkflowFailure(result.observedLeg, raw.run_attempt)
    ) {
      return { ...raw, conclusion: "success", rawConclusion: raw.conclusion };
    }
    return raw;
  }
  // Never allow unknown/legacy proof to be promoted to a successful run.
  return { ...raw, conclusion: result.outcome === "failure" ? "failure" : "neutral" };
}
