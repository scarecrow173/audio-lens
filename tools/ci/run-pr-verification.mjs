import { execFileSync } from "node:child_process";
import { unhydratedLfsRows, verificationCommands } from "./pr-scope.mjs";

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
for (const [program, ...args] of commands) execFileSync(program, args, { stdio: "inherit" });
