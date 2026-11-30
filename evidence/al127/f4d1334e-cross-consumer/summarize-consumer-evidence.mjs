#!/usr/bin/env node
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";

const root = new URL(".", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const artifactDir = join(root, "artifacts");
const outDir = join(root, "lane-output");

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function sha256(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

function findEvidenceJson() {
  if (!existsSync(artifactDir)) return [];
  const found = [];
  const walk = (dir) => {
    for (const ent of readdirSync(dir, { withFileTypes: true })) {
      const path = join(dir, ent.name);
      if (ent.isDirectory()) walk(path);
      else if (/^consumer-evidence-(audiolens|synvelis)\.json$/.test(ent.name)) found.push(path);
    }
  };
  walk(artifactDir);
  return found.sort();
}

const evidenceFiles = findEvidenceJson();
if (evidenceFiles.length === 0) {
  console.error(`no consumer-evidence JSON files under ${artifactDir}`);
  process.exit(1);
}

const runMetadataPath = join(outDir, "workflow-run.json");
const jobsPath = join(outDir, "workflow-jobs.json");
const artifactsListPath = join(outDir, "workflow-artifacts.json");
const runMetadata = existsSync(runMetadataPath) ? readJson(runMetadataPath) : null;
const jobs = existsSync(jobsPath) ? readJson(jobsPath) : [];
const artifactList = existsSync(artifactsListPath) ? readJson(artifactsListPath) : null;

const evidences = evidenceFiles.map((path) => {
  const evidence = readJson(path);
  return {
    artifactFile: relative(root, path).replaceAll("\\", "/"),
    artifactSha256: sha256(path),
    evidence,
  };
});

function artifactDigestFor(evidence) {
  const artifactName = `consumer-evidence-${evidence.consumer?.name}-attempt-${evidence.run?.runAttempt}`;
  return artifactList?.artifacts?.find((a) => a.name === artifactName)?.digest ?? null;
}

const interestingStep =
  /^(Record evidence \+ status|Upload evidence artifact|Cleanup credential|Aggregate evidence table|Enforce not-run-is-not-pass)/;
const stepOutcomes = [];
for (const job of jobs) {
  for (const step of job.steps ?? []) {
    if (interestingStep.test(step.name ?? "")) {
      stepOutcomes.push({
        job: job.name,
        step: step.name,
        status: step.status,
        conclusion: step.conclusion,
        number: step.number,
        startedAt: step.startedAt ?? null,
        completedAt: step.completedAt ?? null,
      });
    }
  }
}

const summary = {
  schema: "al127-cross-consumer-summary/v1",
  generatedAt: new Date().toISOString(),
  fixedTuple: {
    ruviform: "f4d1334ef22af7b9781b27166c763512e8b1f44c",
    audioLens: "365053ba2f44b655e7a1b19572635ac5951a1ab6",
    synvelis: "e4296c688270daf0e0189c671bd1c1931618cbf6",
  },
  workflowRun: runMetadata && {
    databaseId: runMetadata.databaseId,
    url: runMetadata.url,
    status: runMetadata.status,
    conclusion: runMetadata.conclusion,
    event: runMetadata.event,
    headBranch: runMetadata.headBranch,
    headSha: runMetadata.headSha,
    createdAt: runMetadata.createdAt,
    updatedAt: runMetadata.updatedAt,
  },
  artifactList:
    artifactList?.artifacts?.map((a) => ({
      id: a.id,
      name: a.name,
      sizeInBytes: a.size_in_bytes,
      digest: a.digest,
      expired: a.expired,
      createdAt: a.created_at,
      expiresAt: a.expires_at,
    })) ?? [],
  consumers: evidences.map(({ artifactFile, artifactSha256, evidence }) => ({
    consumer: evidence.consumer?.name,
    status: evidence.status,
    statusReason: evidence.statusReason,
    coverage: evidence.coverage,
    accessMode: evidence.accessMode,
    generatedAt: evidence.generatedAt,
    artifactFile,
    artifactSha256,
    artifactDownloadDigest: artifactDigestFor(evidence),
    contract: evidence.contract,
    schemaVersion: evidence.schemaVersion,
    run: evidence.run,
    candidateRuviformRev: evidence.candidate?.ruviformRev,
    requestedRef: evidence.consumer?.requestedRef,
    expectedSha: evidence.consumer?.expectedSha,
    resolvedSha: evidence.consumer?.resolvedSha,
    shaMatch: evidence.consumer?.shaMatch,
    lanes: (evidence.lanes ?? []).map((lane) => ({
      caseId: lane.case_id,
      name: lane.name,
      outcome: lane.outcome,
      requirement: lane.requirement,
      level: lane.level,
      environmentKind: lane.environment_kind,
      oracle: lane.oracle ?? null,
      fixtureVersion: lane.fixture_version ?? null,
      resolvedRuviformSha: lane.resolved_ruviform_sha ?? null,
      command: lane.command,
      feature: lane.feature,
      os: lane.os,
      reason: lane.reason ?? null,
    })),
  })),
  stepOutcomes,
};

writeFileSync(join(outDir, "cross-consumer-summary.json"), `${JSON.stringify(summary, null, 2)}\n`);

const lines = [];
lines.push("# consumer-verify lane outcome summary");
lines.push("");
lines.push(`generated_at: ${summary.generatedAt}`);
if (summary.workflowRun) {
  lines.push(`run: ${summary.workflowRun.databaseId} ${summary.workflowRun.url}`);
  lines.push(
    `run result: ${summary.workflowRun.status}/${summary.workflowRun.conclusion} head=${summary.workflowRun.headSha} branch=${summary.workflowRun.headBranch}`,
  );
}
lines.push("");
for (const consumer of summary.consumers) {
  lines.push(`## ${consumer.consumer}`);
  lines.push("");
  lines.push(
    `- status: ${consumer.status}${consumer.statusReason ? ` (${consumer.statusReason})` : ""}`,
  );
  lines.push(`- accessMode: ${consumer.accessMode}`);
  lines.push(
    `- tuple: ruviform=${consumer.candidateRuviformRev}, requested=${consumer.requestedRef}, expected=${consumer.expectedSha}, resolved=${consumer.resolvedSha}, shaMatch=${consumer.shaMatch}`,
  );
  lines.push(
    `- coverage: pass=${consumer.coverage.pass} fail=${consumer.coverage.fail} notRun=${consumer.coverage.notRun} unsupported=${consumer.coverage.unsupported} skipped=${consumer.coverage.skipped}`,
  );
  lines.push(
    `- artifact: ${consumer.artifactFile} json_sha256=${consumer.artifactSha256} github_artifact_digest=${consumer.artifactDownloadDigest ?? "-"}`,
  );
  lines.push("");
  lines.push("| case_id | outcome | requirement | level | env | oracle | reason |");
  lines.push("|---|---|---|---|---|---|---|");
  for (const lane of consumer.lanes) {
    const reason = (lane.reason ?? "").replaceAll("|", "\\|");
    lines.push(
      `| ${lane.caseId} | ${lane.outcome} | ${lane.requirement} | ${lane.level} | ${lane.environmentKind} | ${lane.oracle ?? "-"} | ${reason || "-"} |`,
    );
  }
  lines.push("");
}
lines.push("## selected step outcomes");
lines.push("");
lines.push("| job | step | status | conclusion |");
lines.push("|---|---|---|---|");
for (const step of stepOutcomes) {
  lines.push(`| ${step.job} | ${step.step} | ${step.status} | ${step.conclusion} |`);
}
lines.push("");
writeFileSync(join(outDir, "cross-consumer-lane-outcomes.md"), lines.join("\n"));

console.log(`summarized ${summary.consumers.length} consumer evidence artifact(s)`);
