import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import * as daily from "../../.ci-shared/ruviform/ci/daily/decide.mjs";
import * as observedProof from "../../.ci-shared/ruviform/ci/provenance/full-ci.mjs";
import { withDailyProof } from "./adapters.mjs";
import { createJobReader, githubRead } from "./proof.mjs";

const cfg = daily.resolveConfig();
if (cfg.help) {
  await daily.main();
} else {
  if (cfg.workflow !== "ci.yml" || cfg.mainRef !== "main")
    throw new Error("AudioLens Daily supports main ci.yml only");
  const fixture = cfg.fixture ? JSON.parse(readFileSync(cfg.fixture, "utf8")) : null;
  if (!fixture && (!cfg.repo || !cfg.token))
    throw new Error("GITHUB_REPOSITORY and GITHUB_TOKEN are required");
  const client = fixture ? daily.createFixtureClient(fixture) : daily.createGitHubClient(cfg);
  const read = fixture
    ? async (run) => {
        const result = fixture.proofs?.[run.id];
        if (!result) throw new Error(`Fixture has no Full CI proof for ${run.id}`);
        return result;
      }
    : createJobReader({ repo: cfg.repo, request: githubRead(cfg.repo, cfg.token), observedProof });
  const observations = new Map();
  const { report, warnings, exitCode } = await daily.execute({
    ...cfg,
    proofSource: "validated-client",
    client: withDailyProof(client, {
      cfg,
      decide: daily.decide,
      read,
      observations,
      observedProof,
    }),
    now: () => new Date().toISOString(),
    sleep: fixture ? async () => {} : (ms) => new Promise((r) => setTimeout(r, ms)),
  });
  report.fullCiProof = Object.fromEntries(observations);
  for (const warning of warnings) {
    console.log(
      "::warning::" +
        warning.replace("ci-summary's expected_sha check", "the per-lane expected_sha check"),
    );
  }
  const macObservations = [...observations]
    .filter(([, item]) => item.observedLeg && item.observedLeg.conclusion !== "success")
    .map(([id, item]) => `run ${id}: macOS observer ${item.observedLeg.conclusion}`);
  for (const message of macObservations) console.log(`::warning::${message}`);
  const table = `${daily.markdownSummary(report)}\n${macObservations.map((msg) => `- ${msg}\n`).join("")}`;
  process.stdout.write(table);
  if (cfg.summaryPath) appendFileSync(cfg.summaryPath, table);
  if (cfg.reportPath) writeFileSync(cfg.reportPath, `${JSON.stringify(report, null, 2)}\n`);
  process.exitCode = exitCode;
}
