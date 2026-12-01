import fs from "node:fs";
import { registerHooks } from "node:module";

const runner = new URL("../../tools/run-formal-kani.mjs", import.meta.url);
const group = "wav-writer-float-encode";
const names = ["wav_writer_float32_sample_exact", "wav_writer_float64_sample_exact"];
const additions = JSON.stringify(names);

// 正規 runner を編集せず、候補だけを試行用インスタンスに追加する。
registerHooks({
  load(url, context, nextLoad) {
    if (url !== runner.href) return nextLoad(url, context);
    const source = fs.readFileSync(runner, "utf8");
    const groups = "const HARNESS_GROUPS = {";
    const registry = "const HARNESSES = [";
    if (!source.includes(groups) || !source.includes(registry) || source.includes(`"${group}":`)) {
      throw new Error("candidate injection no longer applies");
    }
    return {
      format: "module",
      shortCircuit: true,
      source: source
        .replace(groups, `${groups}\n  "${group}": ${additions},`)
        .replace(registry, `${registry}\n  ...${additions},`),
    };
  },
});

await import(runner.href);
