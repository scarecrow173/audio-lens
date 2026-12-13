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
  promoted_by: "Devin worker (scarecrow173/al-frozen-fingerprint)",
  promoted_at: "2026-12-13",
  note: "ruviform pin 36867defc8db395768ddf397bfe746466dcb8542 -> 60519d022002566c737d53eb7994baef61b3cd4f と AL repo 1ef0d4534afe8867f86d22343c26ce47a6ea266e -> 905e93d9870a0578152b03312cd8d82838ee770a の measured_env drift。11件/cell の fingerprint diff うち9件は decoder/feature provenance stamp、2件は AL#388/PR #389 の意図的 additive feature rows で、reverse-check で既存 measurement/decision/lag/time-map の差が残らないことを確認。coordinator 承認に基づき intentional behavioral drift を baseline へ取り込み、lag/stage/rep divergence 0 と clean candidate の errors=0 を満たしたため昇格",
};
fs.writeFileSync(pinPath, `${JSON.stringify(candidate, null, 2)}\n`);
