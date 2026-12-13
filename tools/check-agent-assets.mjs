// Git の index を検査する。未ステージの編集や個人用 excludes は判定に使わない。
import { execFileSync } from "node:child_process";

function git(...args) {
  return execFileSync("git", args, { encoding: "utf8" });
}

function check() {
  const required = ["apm.yml", "apm.lock.yaml", "AGENTS.md"];
  const entries = git("ls-files", "--stage", "-z", "--", ...required).split("\0");
  for (const name of required) {
    if (
      !entries.some(
        (row) =>
          /^100(644|755) [a-f0-9]+ 0\t/.test(row) && row.slice(row.indexOf("\t") + 1) === name,
      )
    ) {
      throw new Error(`missing regular file in index: ${name}`);
    }
  }

  // パターンの優先順位、ディレクトリ、否定規則は gitignore 自身の解釈に任せる。
  // 「*.log」等、APM 以外の ignore 規則は過去の証跡を誤検出するため含めない。
  const lines = git("show", ":.gitignore").split(/\r?\n/);
  const start = lines.indexOf("# BEGIN apm-generated");
  const end = lines.indexOf("# END apm-generated");
  if (
    start < 0 ||
    end <= start ||
    start !== lines.lastIndexOf(lines[start]) ||
    end !== lines.lastIndexOf(lines[end])
  ) {
    throw new Error("expected one apm-generated section in staged .gitignore");
  }
  const rules = lines.slice(start + 1, end).filter((s) => s && !s.startsWith("#"));
  if (!rules.includes("apm_modules/") || !rules.includes(".agents/*")) {
    throw new Error("incomplete apm-generated section in staged .gitignore");
  }
  const matches = git(
    "ls-files",
    "--cached",
    "--ignored",
    "-z",
    ...rules.map((s) => `--exclude=${s}`),
  )
    .split("\0")
    .filter(Boolean);
  if (matches.length) {
    throw new Error(
      `generated APM assets in index: ${matches.map((s) => JSON.stringify(s)).join(", ")}`,
    );
  }
}

try {
  check();
} catch (error) {
  console.error(`check-agent-assets: ${error.message}`);
  process.exitCode = 1;
}
