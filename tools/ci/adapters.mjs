import { verifiedRun } from "./proof.mjs";

export function withDailyProof(client, { read, decide, cfg, observations }) {
  let sha;
  let dispatched = false;
  return {
    ...client,
    async getRefSha(ref) { sha = await client.getRefSha(ref); return sha; },
    async dispatch(args) { await client.dispatch(args); dispatched = true; },
    async listRuns(options) {
      const listed = await client.listRuns(options);
      if (dispatched || listed.truncated) return listed;
      const candidates = (listed.runs ?? []).filter((run) => run.event === "workflow_dispatch");
      const raw = decide({ mainSha: sha, mainRef: cfg.mainRef, runs: candidates });
      const targets = new Set(raw.inFlight.length || raw.unidentifiable.length ? [] : [
        raw.latestVerified?.id,
        raw.attempts.find((run) => run.status === "completed" && run.conclusion === "success")?.id,
      ]);
      return {
        ...listed,
        runs: await Promise.all(listed.runs.map(async (run) => {
            if (run.status !== "completed" || run.conclusion !== "success") return run;
            if (!targets.has(run.id)) return { ...run, conclusion: "neutral" };
            const result = await read(run);
            observations.set(run.id, { attempt: run.run_attempt, outcome: result.outcome, reasons: result.reasons, realGui: result.realGui });
            return verifiedRun(run, result);
          })),
      };
    },
  };
}

export async function prepareTracker({ client, scope, payload, reconcile, shared, read, observations }) {
  if (!reconcile && shared.classifyRun(payload, scope).kind === "skip") return { client, payload };
  const rows = await client.getRunHistory({ workflowFile: scope.workflowFile, branch: scope.branch });
  if (!Array.isArray(rows)) throw new Error("Full CI run history unavailable");
  const event = reconcile ? null : payload.workflow_run;
  const scoped = new Map();
  for (const row of [...rows, ...(event ? [event] : [])]) {
    if (shared.classifyHistoryRecord(row, scope).disposition !== "in") continue;
    const old = scoped.get(row.id);
    if (old == null || row.run_attempt >= old.run_attempt) scoped.set(row.id, row);
  }
  // A bounded proof search never lends raw 'success' to the issue planner.
  // One verified covering candidate is sufficient for its newest-run logic.
  const successes = [...scoped.values()].filter((r) => r.status === "completed" && r.conclusion === "success")
    .sort((a, b) => b.updated_at.localeCompare(a.updated_at) || b.id - a.id);
  const verified = new Map();
  for (const row of successes.slice(0, 12)) {
    const result = await read(row);
    observations.set(row.id, { attempt: row.run_attempt, outcome: result.outcome, reasons: result.reasons, realGui: result.realGui });
    verified.set(row.id, { attempt: row.run_attempt, sha: row.head_sha, row: verifiedRun(row, result) });
    if (result.outcome === "verified" || result.outcome === "legacy") break;
  }
  if (successes.length > 12 && verified.size === 12 &&
      [...verified.values()].every((value) => value.row.conclusion === "failure")) {
    throw new Error("Full CI proof budget exhausted; issue changes held");
  }
  const normalize = (row) => {
    if (row?.status !== "completed" || row.conclusion !== "success") return row;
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
      async getRunHistory() { return rows.map(normalize); },
      async getRunJobs(id) {
        const row = scoped.get(id);
        if (!row) throw new Error("No identified attempt for failure evidence");
        const result = await read(row);
        observations.set(row.id, { attempt: row.run_attempt, outcome: result.outcome, reasons: result.reasons, realGui: result.realGui });
        return [
          ...result.jobs.map(({ name, conclusion }) => ({ name, conclusion })),
          ...result.reasons.map((name) => ({ name, conclusion: "failure" })),
        ];
      },
    },
  };
}
