import assert from "node:assert/strict";
import { test } from "node:test";
import { checkHeadless } from "./check-headless-deps.mjs";

function tree(crate) {
  return ` \r\n  ${crate} v1.2.3-rc.1+build.01 (C:/path with spaces)\r\n`;
}

function inspect(output) {
  const calls = [];
  const report = checkHeadless((command, args) => {
    assert.equal(command, "cargo");
    assert.equal(args[0], "tree");
    assert.ok(args.includes("--locked"));
    assert.equal(args[args.indexOf("--color") + 1], "never");
    assert.equal(args[args.indexOf("-e") + 1], "normal,build,dev");
    assert.equal(args[args.indexOf("--prefix") + 1], "none");
    const crate = args[args.indexOf("-p") + 1];
    calls.push(crate);
    return output(crate);
  });
  assert.equal(new Set(calls).size, 10);
  assert.ok(!calls.includes("al-gui"));
  return report;
}

test("CRLF、拡張版、OS API、似た名前やパスは通す", () => {
  const report = inspect(
    (crate) =>
      tree(crate) +
      "windows-sys v0.6.0 (*)\r\ngpuitools v1.0.0\r\nnon_gpui_client v1.0.0 (/gpui_media)\r\n",
  );
  assert.deepEqual(report, { errors: [], violations: [] });
});

test("不正な root と cargo 失敗があっても前後の違反を失わない", () => {
  for (const bad of [
    "",
    " \r\n",
    "other v1.0.0",
    "al-dataset v1.2.x",
    "al-dataset v1.2.3-01",
    null,
  ]) {
    const report = inspect((crate) => {
      if (crate === "al-dataset") {
        if (bad === null) throw new Error("cargo failed");
        return bad;
      }
      if (crate === "al-cli") return `${tree(crate)}gpui_media v0.2.0 (*)\n`;
      if (crate === "al-observability") return `${tree(crate)}wgpu-core v1.0.0\n`;
      return tree(crate);
    });
    assert.equal(report.errors.length, 1);
    assert.match(report.errors[0], /^al-dataset: /);
    assert.deepEqual(report.violations, [
      "al-cli: gpui_media v0.2.0 (*)",
      "al-observability: wgpu-core v1.0.0",
    ]);
  }
});
