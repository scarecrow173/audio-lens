// Git の index を検査する。未ステージの編集や個人用 excludes は判定に使わない。
import { execFileSync } from "node:child_process";

function git(...args) {
  return execFileSync("git", args, { encoding: "utf8" });
}

// HEAD との差分だけでは checkout 後の検査が空になる。全 index を調べる。
function isPlanningAsset(path) {
  // 旧タスクは移行完了までこの1件だけ許可。親フォルダ自体は許可しない。
  if (path === "docs/tasks/issue-127-obs-noninterference.md") return false;
  // 製品のソースモジュール (archive/reader.rs 等) と資料を区別する。
  if (/^crates\/[^/]+\/(src|tests|benches|examples)\/.+\.rs$/.test(path)) return false;
  if (/^ui\/(src|tests?)\/.+\.[cm]?[jt]sx?$/.test(path)) return false;
  const directories = path.toLowerCase().split("/").slice(0, -1);
  return directories.some((dir) =>
    /^[._-]?(?:(?:implementation|project|work|dev|agent|pr|task|old|docs?)[-_])?(?:plans?|planning|archives?|archived|tasks|roadmaps?|計画|作業計画|アーカイブ|過去計画)$/.test(
      dir,
    ),
  );
}

function check() {
  const planning = git("ls-files", "--cached", "-z").split("\0").filter(isPlanningAsset);
  if (planning.length) {
    throw new Error(
      `tracked plan/archive; use the issue tracker or Git history: ${planning.map((p) => JSON.stringify(p)).join(", ")}`,
    );
  }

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
