import { execFileSync } from "node:child_process";
import { verificationCommands } from "./pr-scope.mjs";

const scope = JSON.parse(process.env.AL_VERIFY_SCOPE ?? "null");
if (scope?.mode !== "adaptive" && scope?.mode !== "full") {
  throw new Error("Missing or unverifiable PR scope; do not mark selection as successful.");
}
for (const [program, ...args] of verificationCommands(scope)) {
  execFileSync(program, args, { stdio: "inherit" });
}
