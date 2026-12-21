import { execFileSync } from "node:child_process";
import {
  assertGpuiHeadlessEvidence,
  unhydratedLfsRows,
  verificationCommands,
} from "./pr-scope.mjs";

const scope = JSON.parse(process.env.AL_VERIFY_SCOPE ?? "null");
if (scope?.mode !== "adaptive" && scope?.mode !== "full" && scope?.mode !== "mq-full") {
  throw new Error("Missing or unverifiable PR scope; do not mark selection as successful.");
}
const commands = verificationCommands(scope);
if (scope.needLfs) {
  const rows = execFileSync("git", ["lfs", "ls-files"], { encoding: "utf8" });
  const pending = unhydratedLfsRows(rows, scope);
  if (pending.length) throw new Error(`LFS fixture not hydrated: ${pending[0]}`);
}
for (const [program, ...args] of commands) {
  if (program !== "mise" || args[1] !== "test-ui-gpui") {
    execFileSync(program, args, { stdio: "inherit" });
    continue;
  }
  let stdout;
  try {
    stdout = execFileSync(program, args, {
      encoding: "utf8",
      maxBuffer: 8 * 1024 * 1024,
      stdio: ["ignore", "pipe", "inherit"],
    });
  } catch (error) {
    if (typeof error.stdout === "string") process.stdout.write(error.stdout);
    throw error;
  }
  process.stdout.write(stdout);
  assertGpuiHeadlessEvidence(stdout);
}
