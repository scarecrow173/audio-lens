import assert from "node:assert/strict";
import test from "node:test";
import * as daily from "../../.ci-shared/ruviform/ci/daily/decide.mjs";
import * as tracker from "../../.ci-shared/ruviform/ci/tracker/tracker.mjs";
import { prepareTracker, withDailyProof } from "./adapters.mjs";

const repo = "test/repo";
const sha = "b".repeat(40);
const rows = (n, conclusion) => ({
  id: n,
  run_attempt: 1,
  head_branch: "main",
  head_sha: sha,
  status: "completed",
  conclusion,
  event: "workflow_dispatch",
  name: "ci",
  path: ".github/workflows/ci.yml",
  head_repository: { full_name: repo },
  html_url: `https://github.com/${repo}/actions/runs/${n}`,
  created_at: `2026-05-01T10:00:0${n}Z`,
  updated_at: `2026-05-01T10:01:0${n}Z`,
  actor: { login: "user" },
  triggering_actor: { login: "user" },
});
const proof = (outcome) => ({
  outcome,
  jobs: [],
  realGui: "not_run",
  reasons: outcome === "verified" ? [] : ["required checkout proof missing"],
});

test("actual Daily execute only skips an attested successful candidate", async () => {
  for (const [outcome, want] of [
    ["verified", "skip-verified"],
    ["failure", "dry-run"],
    ["legacy", "dry-run"],
    ["error", "error"],
  ]) {
    const client = daily.createFixtureClient({ refReads: [sha], runs: [rows(1, "success")] });
    const cfg = {
      mainRef: "main",
      workflow: "ci.yml",
      maxAutoDispatches: 2,
      maxPages: 10,
      maxRechecks: 2,
      dryRun: true,
      repo,
      now: () => "2026-05-01T10:02:00Z",
    };
    const result = await daily.execute({
      ...cfg,
      client: withDailyProof(client, {
        cfg,
        decide: daily.decide,
        observations: new Map(),
        read: async () => {
          if (outcome === "error") throw new Error("HTTP 429");
          return proof(outcome);
        },
      }),
    });
    assert.equal(result.outcome, want);
  }
});

test("Daily sends the last rechecked SHA even when main moves before dispatch", async () => {
  const selected = "c".repeat(40);
  for (const refReads of [[selected], [sha, selected, selected]]) {
    const client = daily.createFixtureClient({ refReads, runs: [] });
    const cfg = {
      mainRef: "main",
      workflow: "ci.yml",
      maxAutoDispatches: 2,
      maxPages: 10,
      maxRechecks: 2,
      confirmTimeoutMs: 1,
      confirmIntervalMs: 1,
      dryRun: false,
      repo,
      now: () => "2026-05-01T10:02:00Z",
      sleep: async () => {},
    };
    const guarded = withDailyProof(client, { cfg, decide: daily.decide, observations: new Map() });
    const result = await daily.execute({ ...cfg, client: guarded });
    assert.equal(result.outcome, "dispatched-unconfirmed"); // fixture does not start a real run
    assert.equal(result.report.decisionSha, selected);
    assert.deepEqual(client.calls.dispatches, [
      { ref: "main", inputs: { expected_sha: selected } },
    ]);
    for (const inputs of [undefined, {}, { expected_sha: "" }, { expected_sha: sha }]) {
      await assert.rejects(guarded.dispatch({ ref: "main", inputs }), /last observed branch SHA/);
    }
    assert.equal(client.calls.dispatches.length, 1);
  }
});

function trackerClient(raw, opened = []) {
  const calls = [];
  return {
    calls,
    ensureLabel: async () => {},
    getRunHistory: async () => raw,
    listOpenIssues: async () => opened,
    compareCommits: async () => "identical",
    getBranchHead: async () => ({ sha }),
    createIssue: async ({ body }) => {
      calls.push("create");
      return { number: 513, body };
    },
    updateIssue: async () => {
      calls.push("update");
    },
    addComment: async () => {
      calls.push("resolution-comment");
    },
    closeIssue: async () => {
      calls.push("close");
    },
  };
}

test("actual Tracker does not close existing issue on a legacy or broken proof; attested recovery does", async () => {
  const old = rows(1, "failure");
  const scope = tracker.defaultScope(repo);
  const checks = [];
  const run = async (history, read, opened = [], event = null) => {
    const client = trackerClient(history, opened);
    const reconcile = event == null;
    const payload = reconcile ? null : { action: "completed", workflow_run: event };
    const guarded = await prepareTracker({
      client,
      scope,
      payload,
      reconcile,
      shared: tracker,
      read,
      observations: new Map(),
    });
    const result = await tracker.run({ ...guarded, scope, reconcile });
    if (result.actions.find((a) => a.type === "create"))
      checks.push(result.actions.find((a) => a.type === "create").state);
    return client.calls;
  };
  assert.deepEqual(await run([old], async () => proof("failure")), ["create"]);
  const open = [{ number: 513, body: tracker.renderBody(scope, checks[0]) }];
  const success = rows(2, "success");
  for (const result of ["legacy", "failure"]) {
    assert.ok(
      !(
        await run(
          [old, success],
          async (r) => proof(r.id === 2 ? result : "failure"),
          open,
          success,
        )
      ).includes("close"),
    );
  }
  assert.ok(
    !(
      await run(
        [old, success],
        async () => {
          throw new Error("HTTP 429");
        },
        open,
      )
    ).includes("close"),
  );
  assert.ok(
    (
      await run([old, success], async (r) => proof(r.id === 2 ? "verified" : "failure"), open)
    ).includes("close"),
  );
});

test("legacy proof does not resurrect covered history; stale API errors cannot block a newer failure", async () => {
  const scope = tracker.defaultScope(repo);
  const run = async (history, read) => {
    const client = trackerClient(history);
    const guarded = await prepareTracker({
      client,
      payload: null,
      scope,
      reconcile: true,
      shared: tracker,
      read,
      observations: new Map(),
    });
    await tracker.run({ ...guarded, scope, reconcile: true });
    return client.calls;
  };
  assert.deepEqual(
    await run([rows(1, "failure"), rows(2, "success")], async () => proof("legacy")),
    [],
  );
  const queried = [];
  assert.deepEqual(
    await run([rows(1, "success"), rows(2, "failure")], async (r) => {
      queried.push(r.id);
      if (r.id === 1) throw new Error("HTTP 404");
      return proof("failure");
    }),
    ["create"],
  );
  assert.deepEqual(queried, [2]);
});

test("Daily only queries evidence for the success that can skip the latest current-SHA attempt", async () => {
  const cfg = {
    mainRef: "main",
    workflow: "ci.yml",
    maxAutoDispatches: 2,
    maxPages: 10,
    maxRechecks: 2,
    dryRun: true,
    repo,
    now: () => "2026-05-01T10:02:00Z",
  };
  for (const [head, history] of [
    ["c".repeat(40), [rows(1, "success")]],
    [sha, [rows(1, "success"), rows(2, "failure")]],
  ]) {
    const client = daily.createFixtureClient({ refReads: [head], runs: history });
    const queried = [];
    const result = await daily.execute({
      ...cfg,
      client: withDailyProof(client, {
        cfg,
        decide: daily.decide,
        observations: new Map(),
        read: async (raw) => {
          queried.push(raw.id);
          throw new Error("HTTP 404 on a stale success");
        },
      }),
    });
    assert.equal(result.outcome, "dry-run");
    assert.equal(result.report.decisionSha, head);
    assert.deepEqual(queried, []);
  }
});
