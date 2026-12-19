import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import * as shared from "../../.ci-shared/ruviform/ci/tracker/tracker.mjs";
import { prepareTracker } from "./adapters.mjs";
import { createJobReader, githubRead } from "./proof.mjs";

const parsed = shared.parseTrackerArgs(process.argv, process.env);
if (!parsed.ok) throw new Error(parsed.error);
if (parsed.help) {
  await shared.main();
} else {
  const args = parsed.args;
  const scope = shared.defaultScope(args.repo);
  if (
    args.branch !== scope.branch ||
    args.workflow !== scope.workflow ||
    (args.workflowFile ?? scope.workflowFile) !== scope.workflowFile ||
    args.label !== scope.label
  ) {
    throw new Error("AudioLens Tracker supports its existing main ci-failure scope only");
  }
  const reconcile = args.mode === "reconcile";
  const payload = reconcile ? null : JSON.parse(readFileSync(args.event, "utf8"));
  const read = createJobReader({
    repo: args.repo,
    request: githubRead(args.repo, process.env.GH_TOKEN),
  });
  const observations = new Map();
  const report = {
    schemaVersion: 1,
    kind: "ci-issue-tracker",
    mode: args.mode,
    repo: args.repo,
    scope: { workflow: scope.workflow, branch: scope.branch, label: scope.label },
  };
  try {
    const guarded = await prepareTracker({
      client: shared.makeGhClient({ repo: args.repo }),
      scope,
      payload,
      reconcile,
      shared,
      read,
      observations,
    });
    const {
      classified,
      effective,
      canonical,
      mainHead,
      applied: actions,
    } = await shared.run({
      ...guarded,
      scope,
      reconcile,
    });
    Object.assign(report, { classified, effective, canonical, mainHead, actions });
  } catch (error) {
    report.error = error.message;
    process.exitCode = 1;
  }
  report.fullCiProof = Object.fromEntries(observations);
  report.generatedAt = new Date().toISOString();
  const table = [
    "## ci-issue-tracker",
    "",
    `- mode: ${report.mode}`,
    `- repo: ${args.repo} / ci.yml / main`,
    `- main HEAD: ${report.mainHead ?? "-"}`,
    `- canonical issue: ${report.canonical == null ? "-" : `#${report.canonical}`}`,
    "- real GUI: NotRun (Full CI is not a real-window test)",
    ...(report.error ? [`- error: ${report.error}`] : []),
    ...(report.actions ?? []).map(
      (a) => `- ${a.type}${a.issue ? ` #${a.issue}` : ""}${a.reason ? `: ${a.reason}` : ""}`,
    ),
    "",
  ].join("\n");
  process.stdout.write(table);
  if (args.report) writeFileSync(args.report, `${JSON.stringify(report, null, 2)}\n`);
  const summaryPath = args.summary ?? process.env.GITHUB_STEP_SUMMARY;
  if (summaryPath) appendFileSync(summaryPath, table);
}
