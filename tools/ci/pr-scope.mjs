import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const PACKAGE_ID = /^[a-zA-Z][a-zA-Z0-9_-]*$/;
const DISPLAY_MODES = new Set(["skip", "adaptive", "full", "mq-full"]);
const DOCS = /^(?:(?:README(?:\.[a-z]+)?|CHANGELOG|CONTRIBUTING)\.md|docs\/[A-Za-z0-9_./-]+\.md)$/i;
const RUST_SOURCE = /^(?:src|tests|examples|benches)\/.+\.rs$/;

export function validChangedPath(file) {
  return (
    typeof file === "string" &&
    file
      .split("/")
      .every(
        (part) =>
          part !== "" &&
          part !== "." &&
          part !== ".." &&
          !part.includes("\\") &&
          [...part].every((char) => char.charCodeAt(0) >= 32),
      )
  );
}

function normalizeFiles(files) {
  return Array.isArray(files) && files.length > 0 && files.every(validChangedPath)
    ? [...new Set(files)].sort()
    : null;
}

function fullResult(mode, reason) {
  return {
    mode,
    reason,
    packages: [],
    needGpui: true,
    needHeadless: mode === "mq-full",
    needLfs: true,
  };
}

function graphFromMetadata(metadata) {
  if (!path.isAbsolute(metadata?.workspace_root ?? "")) throw new Error("missing workspace root");
  const workspace = new Set(metadata.workspace_members);
  if (!workspace.size || workspace.size !== metadata.workspace_members.length) {
    throw new Error("workspace member inventory invalid");
  }
  const byDirectory = new Map();
  const byName = new Map();
  for (const candidate of metadata.packages) {
    if (!workspace.delete(candidate.id)) continue;
    if (
      !PACKAGE_ID.test(candidate.name) ||
      !path.isAbsolute(candidate.manifest_path) ||
      path.basename(candidate.manifest_path) !== "Cargo.toml" ||
      !Array.isArray(candidate.dependencies)
    ) {
      throw new Error("invalid workspace package");
    }
    const directory = path.dirname(candidate.manifest_path);
    const relative = path.relative(metadata.workspace_root, directory).split(path.sep).join("/");
    if (
      !relative ||
      !validChangedPath(relative) ||
      byDirectory.has(directory) ||
      byName.has(candidate.name)
    ) {
      throw new Error("workspace package directories/names do not identify unique children");
    }
    const member = { ...candidate, relative };
    byDirectory.set(directory, member);
    byName.set(member.name, member);
  }
  if (workspace.size) throw new Error("metadata omitted workspace members");
  const reverse = new Map([...byName.keys()].map((name) => [name, []]));
  for (const member of byName.values()) {
    for (const dep of member.dependencies) {
      if (!dep?.path) continue; // Registries/git crates are not workspace members.
      if (!path.isAbsolute(dep.path)) throw new Error("non-absolute local dependency");
      const owner = byDirectory.get(path.normalize(dep.path));
      if (owner) reverse.get(owner.name).push(member.name);
    }
  }
  const roots = [...byName.values()].sort((a, b) => b.relative.length - a.relative.length);
  return { byName, reverse, roots };
}

export function scopeForChanges({ mode, files, metadata }) {
  if (mode === "mq-full") return fullResult(mode, "merge-group");
  if (mode === "full" || !DISPLAY_MODES.has(mode)) return fullResult("full", "precheck-full");
  const normalized = normalizeFiles(files);
  if (!normalized) return fullResult("full", "unknown-diff");
  const relevant = normalized.filter((file) => !DOCS.test(file));
  if (mode === "skip" && relevant.length === 0)
    return {
      mode: "skip",
      reason: "docs-only",
      packages: [],
      needGpui: false,
      needHeadless: false,
      needLfs: false,
    };
  if (mode === "skip" || relevant.length === 0) return fullResult("full", "inconsistent-precheck");
  try {
    const { reverse, roots, byName } = graphFromMetadata(metadata);
    const dirty = new Set();
    for (const file of relevant) {
      const owner = roots.find((member) => file.startsWith(`${member.relative}/`));
      const inner = owner && file.slice(owner.relative.length + 1);
      if (!owner || !(inner === "Cargo.toml" || RUST_SOURCE.test(inner))) {
        return fullResult("full", "unknown-build-or-asset-path");
      }
      dirty.add(owner.name);
    }
    // Include optional/build/dev/target edges: cargo metadata --no-deps
    // exposes declarations, not a single feature-resolved dependency graph.
    const queue = [...dirty];
    for (const name of queue) {
      for (const dependent of reverse.get(name)) {
        if (!dirty.has(dependent)) {
          dirty.add(dependent);
          queue.push(dependent);
        }
      }
    }
    if (dirty.size * 2 > byName.size) return fullResult("full", "majority");
    return {
      mode: "adaptive",
      reason: "affected-reverse-closure",
      packages: [...dirty].sort(),
      needGpui: dirty.has("al-gui"),
      needHeadless: false,
      // Tracked LFS assets currently occur under these crates; expanded scopes
      // include the reverse deps that run these suites.
      needLfs: dirty.has("al-gui") || dirty.has("al-media"),
    };
  } catch {
    return fullResult("full", "unavailable-workspace-graph");
  }
}

// git lfs ls-files marks pointer-only files '-' and hydrated files '*'.
export function unhydratedLfsRows(output, scope) {
  if (!scope.needLfs) return [];
  const selected = scope.mode === "adaptive" ? new Set(scope.packages) : null;
  const rows = output
    .split(/\r?\n/)
    .filter((line) => line.trim())
    .map((line) => {
      const match = line.match(/^[a-f0-9]{4,64}\s+([*-])\s+(.+)$/);
      if (!match || !validChangedPath(match[2])) {
        throw new Error("Cannot verify the tracked LFS fixture inventory.");
      }
      return { pending: match[1] === "-", file: match[2] };
    })
    .filter(
      ({ file }) =>
        selected == null || (file.startsWith("crates/") && selected.has(file.split("/")[1])),
    );
  if (rows.length === 0) throw new Error("No tracked LFS fixtures found in the required scope.");
  return rows.filter(({ pending }) => pending).map(({ file }) => file);
}

export function verificationCommands(scope, { local = false } = {}) {
  if (scope.mode === "skip") return [];
  if (!["adaptive", "full", "mq-full"].includes(scope.mode)) throw new Error("unknown check mode");
  const selected = scope.mode === "adaptive" ? scope.packages : [];
  if (
    scope.mode === "adaptive" &&
    (!selected.length || !selected.every((id) => PACKAGE_ID.test(id)))
  )
    throw new Error("adaptive verification requires real package IDs");
  const packageArgs = selected.length ? selected.flatMap((id) => ["-p", id]) : ["--workspace"];
  const productionGpui = scope.mode !== "adaptive" || selected.includes("al-gui");
  const features = productionGpui ? ["--features", "al-gui/gpui"] : [];
  const out = [
    ["cargo", "fmt", "--all", "--", "--check"],
    [
      "cargo",
      "clippy",
      "--locked",
      ...packageArgs,
      "--all-targets",
      ...(local ? [] : ["--profile", "ci"]),
      ...features,
      "--",
      "-D",
      "warnings",
    ],
    [
      "cargo",
      "nextest",
      "run",
      "--locked",
      ...packageArgs,
      ...(local ? [] : ["--cargo-profile", "ci"]),
      "--no-tests=fail",
      ...features,
    ],
  ];
  if (productionGpui) {
    out.push(
      [
        "cargo",
        "build",
        "--locked",
        "--profile",
        "ci",
        "-p",
        "al-gui",
        "--features",
        "gpui",
        "--bin",
        "al-desktop",
      ],
      ["test", "-x", "target/ci/al-desktop"],
    );
  }
  if (scope.mode !== "adaptive") {
    out.push(
      [
        "cargo",
        "build",
        "--locked",
        "--profile",
        "ci",
        "-p",
        "al-cli",
        "--bin",
        "al",
        "--bin",
        "al-ctl",
      ],
      ["test", "-x", "target/ci/al"],
      ["test", "-x", "target/ci/al-ctl"],
    );
  }
  if (scope.mode === "mq-full") out.push(["mise", "run", "test-ui-gpui", "--locked"]);
  return out;
}

export function assertGpuiHeadlessEvidence(stdout) {
  const passed = /^test result: ok[.] [1-9][0-9]* passed; 0 failed;/m.test(stdout);
  const headlessReceipt =
    /^test gpui_and_fake_run_the_same_scenarios_with_equal_evidence \.\.\. ok\r?$/m.test(stdout);
  if (!passed || !headlessReceipt) {
    throw new Error(
      "Merge Queue requires a nonempty headless GPUI suite with the real parity test.",
    );
  }
}

function tryCommand(program, args) {
  try {
    return execFileSync(program, args, { encoding: "utf8", maxBuffer: 4 * 1024 * 1024 });
  } catch {
    return null;
  }
}

function parseJson(value) {
  try {
    return JSON.parse(value);
  } catch {
    return null;
  }
}

function main() {
  const mode = process.env.PRECHECK_MODE;
  const files = parseJson(process.env.CHANGED_FILES);
  const relevant = normalizeFiles(files)?.some((file) => !DOCS.test(file));
  const metadata =
    mode === "adaptive" && relevant
      ? parseJson(
          tryCommand("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"]),
        )
      : null;
  const scope = scopeForChanges({ mode, files, metadata });
  const report = { ...scope, commands: verificationCommands(scope) };
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(
      process.env.GITHUB_OUTPUT,
      `scope=${JSON.stringify(scope)}\nmode=${scope.mode}\nneed_gpui=${scope.needGpui}\nneed_headless=${scope.needHeadless}\nneed_lfs=${scope.needLfs}\npackages=${JSON.stringify(scope.packages)}\n`,
    );
  }
  process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
