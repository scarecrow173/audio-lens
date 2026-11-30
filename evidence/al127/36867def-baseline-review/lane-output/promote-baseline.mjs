import fs from "node:fs";

const [candidatePath, pinPath] = process.argv.slice(2);
if (!candidatePath || !pinPath) {
  console.error("usage: node promote-baseline.mjs <candidate-json> <pin-json>");
  process.exit(2);
}
const candidate = JSON.parse(fs.readFileSync(candidatePath, "utf8"));
candidate.approval = {
  kind: "repin",
  issue: "https://github.com/scarecrow173/audio-lens/issues/127",
  promoted_by: "Devin worker (chore/127-36867def-frozen-baseline-review)",
  promoted_at: "2026-11-30",
  note: "ruviform pin ef848f5c12a7b31a86c4c8a7196c22a1517a1f11 -> 36867defc8db395768ddf397bfe746466dcb8542 と AL repo 6b5c2e662c1ec450861fb9109d49ffce2dcf4209 -> 1ef0d4534afe8867f86d22343c26ce47a6ea266e の measured_env drift。11件/cell の fingerprint diff は decoder/feature provenance rev stamp に帰属すると artifact hash reverse-check で確認し、lag/stage/rep divergence 0、既存 pin 閾値内の performance review を満たしたため昇格",
};
fs.writeFileSync(pinPath, `${JSON.stringify(candidate, null, 2)}\n`);
