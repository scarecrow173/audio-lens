import fs from "node:fs";
import { registerHooks } from "node:module";

const runner = new URL("../../tools/run-formal-kani.mjs", import.meta.url);
const registry = "const HARNESSES = [";
const names = ["mp4_pcm_float32_sample_exact", "mp4_pcm_float64_sample_exact"];

registerHooks({
  load(url, context, nextLoad) {
    if (url !== runner.href) return nextLoad(url, context);
    const source = fs.readFileSync(runner, "utf8");
    if (names.every((name) => source.includes(`"${name}"`))) return nextLoad(url, context);
    if (source.split(registry).length !== 2 || names.some((name) => source.includes(`"${name}"`))) {
      throw new Error("candidate injection no longer applies");
    }
    return {
      format: "module",
      shortCircuit: true,
      source: source.replace(registry, `${registry}\n  ...${JSON.stringify(names)},`),
    };
  },
});

await import(runner.href);
