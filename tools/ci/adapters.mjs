import { verifiedRun } from "./proof.mjs";

export function withDailyProof(client, { read, decide, cfg, observations, observedProof }) {
  let sha;
  let dispatched = false;
  return {
    ...client,
    async getRefSha(ref) {
      sha = await client.getRefSha(ref);
      return sha;
    },
    async dispatch(args) {
      // Manual dispatch may omit expected_sha; the scheduler never may.
      if (!/^[0-9a-f]{40}$/.test(sha ?? "") || args.inputs?.expected_sha !== sha)
        throw new Error("Daily dispatch requires the last observed branch SHA as expected_sha");
      await client.dispatch(args);
      dispatched = true;
    },
    async listRuns(options) {
      const listed = await client.listRuns(options);
      if (dispatched || listed.truncated) return listed;
      const candidates = (listed.runs ?? []).filter((run) => run.event === "workflow_dispatch");
      const raw = decide({ mainSha: sha, mainRef: cfg.mainRef, runs: candidates });
      // A v7 reported failure may verify only when exact packed L/W proof
      // establishes that the current observed macOS failure explains it.
      const latest = raw.latest;
      const target =
        !raw.inFlight?.length &&
        !raw.unidentifiable?.length &&
        latest?.status === "completed" &&
        ["success", "failure"].includes(latest.conclusion)
          ? latest
          : null;
      return {
        ...listed,
        runs: await Promise.all(
          listed.runs.map(async (run) => {
            const isCandidate =
              target != null &&
              run.id === target.id &&
              run.run_attempt === target.run_attempt &&
              run.head_sha === sha;
            if (!isCandidate) {
              return run.status === "completed" && run.conclusion === "success"
                ? { ...run, conclusion: "neutral" }
                : run;
            }
            let result;
            try {
              result = await read(run);
            } catch (error) {
              if (run.conclusion !== "failure") throw error;
              // Preserve known failures if immutable proof cannot be retrieved.
              observations.set(run.id, {
                attempt: run.run_attempt,
                outcome: "unknown",
                reasons: [error.message],
              });
              return run;
            }
            observations.set(run.id, {
              attempt: run.run_attempt,
              outcome: result.outcome,
              schema: result.schema,
              reasons: result.reasons,
              realGui: result.realGui,
              ...(result.observedLeg
                ? { observedLeg: result.observedLeg, rawConclusion: run.conclusion }
                : {}),
            });
            return run.conclusion === "failure" && result.outcome !== "verified"
              ? run
              : verifiedRun(run, result, observedProof);
          }),
        ),
      };
    },
  };
}

export async function prepareTracker({
  client,
  scope,
  payload,
  reconcile,
  shared,
  read,
  observations,
}) {
  if (!reconcile && shared.classifyRun(payload, scope).kind === "skip") return { client, payload };
  const rows = await client.getRunHistory({
    workflowFile: scope.workflowFile,
    branch: scope.branch,
  });
  if (!Array.isArray(rows)) throw new Error("Full CI run history unavailable");
  const event = reconcile ? null : payload.workflow_run;
  const scoped = new Map();
  for (const row of [...rows, ...(event ? [event] : [])]) {
    if (shared.classifyHistoryRecord(row, scope).disposition !== "in") continue;
    const old = scoped.get(row.id);
    if (old == null || row.run_attempt >= old.run_attempt) scoped.set(row.id, row);
  }
  const newestFirst = (a, b) => b.updated_at.localeCompare(a.updated_at) || b.id - a.id;
  const nativeFailures = [...scoped.values()]
    .filter((r) => r.status === "completed" && shared.FAILURE_CONCLUSIONS.includes(r.conclusion))
    .sort(newestFirst);
  const latestNativeFailure = nativeFailures[0];
  const strictlyNewer = (a, b) =>
    b == null ||
    shared.compareRunOrder(
      { id: a.id, attempt: a.run_attempt, updatedAt: a.updated_at },
      { runId: b.id, attempt: b.run_attempt, updatedAt: b.updated_at },
    ) === "newer";
  const successes = [...scoped.values()]
    .filter(
      (r) =>
        r.status === "completed" &&
        r.conclusion === "success" &&
        strictlyNewer(r, latestNativeFailure),
    )
    .sort(newestFirst);
  const verified = new Map();
  let legacy = null;
  for (const row of successes.slice(0, 12)) {
    let result;
    try {
      result = await read(row);
    } catch (error) {
      observations.set(row.id, {
        attempt: row.run_attempt,
        outcome: "unknown",
        reasons: [error.message],
      });
      continue;
    }
    observations.set(row.id, {
      attempt: row.run_attempt,
      outcome: result.outcome,
      schema: result.schema,
      reasons: result.reasons,
      realGui: result.realGui,
    });
    verified.set(row.id, {
      attempt: row.run_attempt,
      sha: row.head_sha,
      row: verifiedRun(row, result),
    });
    if (result.outcome === "legacy") legacy = row;
    // Older successes cannot resolve a newer known failure, and the old
    // planner needs only the newest candidate for coverage.
    break;
  }

  // Preserve the migration boundary of the old tracker. A legacy success
  // cannot close an existing Issue, but must not resurrect historical
  // failures whose resolution the previous tracker had already accepted.
  const historical = new Set();
  let opened;
  if (legacy && latestNativeFailure && strictlyNewer(legacy, latestNativeFailure)) {
    opened = await client.listOpenIssues(scope.label);
    const managed = opened.some((issue) => {
      if (issue?.pull_request != null) return false;
      const marker = shared.parseMarker(issue?.body ?? "");
      return marker != null && shared.scopeMatches(marker.scope, scope);
    });
    if (!managed) {
      const compared = new Map();
      for (const old of nativeFailures) {
        if (!strictlyNewer(legacy, old)) continue;
        if (!compared.has(old.head_sha)) {
          try {
            compared.set(old.head_sha, await client.compareCommits(old.head_sha, legacy.head_sha));
          } catch {
            // Indeterminate legacy coverage is not a newly observed product
            // failure. A fresh failure newer than this run is still tracked.
            compared.set(old.head_sha, "unknown");
          }
        }
        if (["identical", "ahead", "unknown"].includes(compared.get(old.head_sha))) {
          historical.add(`${old.id}:${old.run_attempt}`);
        }
      }
    }
  }
  const normalize = (row) => {
    if (row?.status !== "completed") return row;
    if (historical.has(`${row.id}:${row.run_attempt}`)) return { ...row, conclusion: "neutral" };
    if (row.conclusion !== "success") return row;
    const evidence = verified.get(row.id);
    if (evidence?.attempt === row.run_attempt && evidence.sha === row.head_sha) {
      return { ...row, conclusion: evidence.row.conclusion };
    }
    return { ...row, conclusion: "neutral" };
  };
  return {
    payload: event == null ? payload : { ...payload, workflow_run: normalize(event) },
    client: {
      ...client,
      async getRunHistory() {
        return rows.map(normalize);
      },
      async listOpenIssues(label) {
        return opened ?? client.listOpenIssues(label);
      },
      async getRunJobs(id) {
        const row = scoped.get(id);
        if (!row) throw new Error("No identified attempt for failure evidence");
        const result = await read(row);
        observations.set(row.id, {
          attempt: row.run_attempt,
          outcome: result.outcome,
          schema: result.schema,
          reasons: result.reasons,
          realGui: result.realGui,
        });
        return [
          ...result.jobs.map(({ name, conclusion }) => ({ name, conclusion })),
          ...result.reasons.map((name) => ({ name, conclusion: "failure" })),
        ];
      },
    },
  };
}
