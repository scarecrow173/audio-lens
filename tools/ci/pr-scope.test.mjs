import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";
import {
  assertGpuiHeadlessEvidence,
  scopeForChanges,
  unhydratedLfsRows,
  verificationCommands,
} from "./pr-scope.mjs";

const root = path.resolve("fixture-workspace");
const names = [
  "al-core",
  "al-job",
  "al-media",
  "al-gui",
  "al-cli",
  "al-service",
  "al-observability",
  "al-testkit",
];
const local = (name) => path.join(root, "crates", name);
const deps = {
  "al-job": ["al-core"],
  "al-media": ["al-core", "al-job", "al-testkit"],
  "al-gui": ["al-media", "al-job", "al-service", "al-testkit"],
  "al-cli": ["al-core", "al-service", "al-observability", "al-testkit"],
  "al-service": ["al-media", "al-job"],
};
const metadata = {
  workspace_root: root,
  workspace_members: names.map((name) => name),
  packages: names.map((name) => ({
    id: name,
    name,
    manifest_path: path.join(local(name), "Cargo.toml"),
    dependencies: (deps[name] ?? []).map((dep) => ({
      name: dep,
      rename: "compiled_alias",
      optional: true,
      kind: "dev",
      path: local(dep),
    })),
  })),
};
const impact = (files, mode = "adaptive") => scopeForChanges({ mode, files, metadata });

test("small scope includes transitive reverse dependencies and no unrelated GPUI", () => {
  const s = impact(["crates/al-observability/src/lib.rs", "docs/vision.md"]);
  assert.equal(s.mode, "adaptive");
  assert.deepEqual(s.packages, ["al-cli", "al-observability"]);
  assert.equal(s.needGpui, false);
  assert.equal(s.needLfs, false);
  const [fmt, lint, nextest] = verificationCommands(s);
  assert.deepEqual(fmt, ["cargo", "fmt", "--all", "--", "--check"]);
  assert.ok(lint.includes("--all-targets"));
  assert.ok(nextest.includes("--no-tests=fail"));
  assert.ok(!lint.includes("--features"));
  assert.ok(!nextest.includes("--workspace"));
});

test("transitive exact cutoff retains all GUI/media crates and flags tracked LFS", () => {
  const s = impact(["crates/al-media/tests/aac.rs"]);
  assert.equal(s.mode, "adaptive");
  assert.deepEqual(s.packages, ["al-cli", "al-gui", "al-media", "al-service"]);
  assert.equal(s.needGpui, true);
  assert.equal(s.needLfs, true);
  const commands = verificationCommands(s);
  assert.ok(commands[1].includes("al-gui/gpui"));
  assert.ok(commands[2].includes("al-gui/gpui"));
  assert.ok(commands.some((cmd) => cmd.includes("al-desktop")));
  assert.ok(commands.flat().every((arg) => arg !== "--all-features"));
  assert.equal(impact(["crates/al-core/src/lib.rs"]).mode, "full");
});

test("unknown/build/LFS/system changes and unavailable metadata fail closed", () => {
  for (const file of [
    "unknown.txt",
    "Cargo.toml",
    "Cargo.lock",
    ".cargo/config.toml",
    "crates/al-gui/build.rs",
    "crates/al-media/tests/fixtures/aac_lc_48k_mono.mp4",
    "crates/al-gui/../../README.md",
    "crates/al-gui/tests/strange\nname.rs",
  ]) {
    assert.equal(impact([file]).mode, "full", file);
  }
  assert.equal(impact([]).mode, "full");
  assert.equal(impact([null]).mode, "full");
  assert.equal(
    scopeForChanges({ mode: "adaptive", files: ["crates/al-gui/src/lib.rs"] }).mode,
    "full",
  );
  assert.equal(impact(["crates/al-gui/src/lib.rs"], "skip").mode, "full");
});

test("safe docs have no commands; merge group always links both products and has headless/LFS", () => {
  assert.deepEqual(verificationCommands(impact(["README.md", "docs/example.md"], "skip")), []);
  const result = impact(["README.md"], "mq-full");
  assert.equal(result.mode, "mq-full");
  assert.equal(result.needLfs, true);
  assert.equal(result.needHeadless, true);
  const commands = verificationCommands(result);
  assert.ok(commands[1].includes("--workspace"));
  assert.ok(commands[2].includes("--no-tests=fail"));
  assert.ok(commands.some((cmd) => cmd.includes("al-desktop")));
  assert.ok(commands.some((cmd) => cmd.includes("al-ctl") && cmd.includes("al")));
  assert.deepEqual(commands.at(-1), ["mise", "run", "test-ui-gpui", "--locked"]);
});

test("build, dev and normal reverse edges are retained; nonmembers cannot become test targets", () => {
  const mixed = structuredClone(metadata);
  const pkg = (name) => mixed.packages.find((candidate) => candidate.name === name);
  pkg("al-service").dependencies = [{ name: "al-media", kind: "build", path: local("al-media") }];
  pkg("al-cli").dependencies = [
    { name: "al-service", kind: null, optional: true, path: local("al-service") },
  ];
  pkg("al-gui").dependencies = [
    { name: "al-media", kind: "dev", rename: "media_alias", path: local("al-media") },
  ];
  mixed.packages.push({
    id: "nonmember",
    name: "nonmember",
    manifest_path: path.join(root, "extras", "Cargo.toml"),
    dependencies: [{ name: "al-media", kind: "dev", path: local("al-media") }],
  });
  const result = scopeForChanges({
    mode: "adaptive",
    files: ["crates/al-media/src/lib.rs"],
    metadata: mixed,
  });
  assert.deepEqual(result.packages, ["al-cli", "al-gui", "al-media", "al-service"]);
  assert.equal(
    scopeForChanges({ mode: "adaptive", files: ["extras/src/lib.rs"], metadata: mixed }).mode,
    "full",
  );
});

test("cannot satisfy required LFS scope with empty or unrelated inventory", () => {
  const s = impact(["crates/al-gui/src/lib.rs"]);
  assert.equal(s.needLfs, true);
  assert.throws(() => unhydratedLfsRows("", s), /No tracked LFS fixtures/);
  assert.throws(
    () => unhydratedLfsRows("aaaaa - samples/reference/file.wav", s),
    /No tracked LFS fixtures/,
  );
  assert.throws(
    () => unhydratedLfsRows("insufficient format", s),
    /Cannot verify the tracked LFS fixture inventory/,
  );
  assert.deepEqual(unhydratedLfsRows("abc12 * crates/al-gui/tests/fixture.bin", s), []);
});

test("MQ requires a nonempty headless run and the actual GPUI/Fake parity case", () => {
  const parity = "test gpui_and_fake_run_the_same_scenarios_with_equal_evidence ... ok";
  const nonempty = "test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out";
  assert.doesNotThrow(() => assertGpuiHeadlessEvidence([parity, nonempty, ""].join("\n")));
  assert.throws(() => assertGpuiHeadlessEvidence(nonempty), /real parity test/);
  assert.throws(
    () =>
      assertGpuiHeadlessEvidence([parity, nonempty.replace("18 passed", "0 passed")].join("\n")),
    /nonempty headless GPUI/,
  );
});
