// Guard: headless crates must not depend on GUI/WebView/GPU/windowing
// framework crates (docs/designs/ruviform-dependency-ci.md §7). Invoked
// via `mise run check-cli-headless`. Portable across
// Windows/macOS/Linux (no POSIX text tools).
import { execFileSync } from "node:child_process";

// Crates that must stay free of GUI framework dependencies. `al-viz`
// was removed by AL#106 (portable export moved to al-dataset; the
// static report and display products were deleted). `al-math` was
// removed in AL#101 (its kernels moved to the ruviform-numeric
// dependency, checked transitively via the remaining crates' dep
// trees).
// `al-service` is the shared headless service layer consumed by both
// `al-cli` and `al-gui` (AL#105); it must stay GUI-free. `al-gui` is
// the GUI crate itself and is intentionally absent — presentation
// crates own the GUI deps.
const HEADLESS_CRATES = [
  "al-cli",
  "al-core",
  "al-job",
  "al-dataset",
  "al-media",
  "al-locate",
  "al-analysis",
  "al-service",
  "al-testkit",
  "al-observability",
];

// Curated exact package names of GUI/WebView/GPU/windowing framework
// crates. OS API crates (`windows-sys`, `windows-targets`, `winapi`,
// `libc`, …) are deliberately NOT listed — they are not GUI frameworks.
const EXACT = new Set([
  "azul",
  "druid",
  "eframe",
  "egui",
  "fltk",
  "gdk",
  "gdk4",
  "gpui",
  "gtk",
  "gtk4",
  "iced",
  "naga",
  "ruviform-ui-gpui",
  "ruviform-ui-webview",
  "slint",
  "tao",
  "tauri",
  "tauri-runtime",
  "webkit2gtk",
  "webview2-com",
  "wgpu",
  "winit",
  "wry",
]);

// Prefix families for scoped crate ecosystems.
const PREFIXES = [
  "egui-",
  "gdk-",
  "gpui-",
  "gpui_",
  "gtk-",
  "iced-",
  "iced_",
  "qt-",
  "qt6-",
  "tauri-",
  "webview2-",
  "wgpu-",
  "winit-",
];

function isGuiFramework(name) {
  if (EXACT.has(name)) {
    return true;
  }
  return PREFIXES.some((p) => name.startsWith(p));
}

// cargo tree --prefix none の先頭は選択したパッケージ本体。
// パス・(*) を含む後続部分は版トークンの外側。数値の先頭ゼロは build のみ許容。
function validRoot(crate, line) {
  const [name, version] = line.split(/\s+/, 2);
  if (name !== crate || !version) return false;
  const match =
    /^v(\d+)\.(\d+)\.(\d+)(?:-([\da-zA-Z-]+(?:\.[\da-zA-Z-]+)*))?(?:\+[\da-zA-Z-]+(?:\.[\da-zA-Z-]+)*)?$/.exec(
      version,
    );
  if (!match) return false;
  const [, major, minor, patch, pre] = match;
  return ![major, minor, patch, ...(pre?.split(".") ?? [])].some((part) => /^0\d+$/.test(part));
}

export function checkHeadless(run = execFileSync) {
  const errors = [];
  const violations = [];
  for (const crate of HEADLESS_CRATES) {
    let lines;
    try {
      const output = run(
        "cargo",
        [
          "tree",
          "--locked",
          "--color",
          "never",
          "-p",
          crate,
          "-e",
          "normal,build,dev",
          "--prefix",
          "none",
        ],
        { encoding: "utf8" },
      );
      lines = output.trim().split(/\r?\n/);
    } catch (error) {
      errors.push(`${crate}: ${error.message}`);
      continue;
    }
    if (!validRoot(crate, lines[0])) {
      errors.push(`${crate}: missing or invalid cargo tree root`);
      continue;
    }
    for (const line of lines) {
      const m = line.match(/^\s*([A-Za-z0-9_-]+)\s+v[\d.]+/);
      if (m && isGuiFramework(m[1])) violations.push(`${crate}: ${line.trim()}`);
    }
  }
  return { errors, violations };
}

// import.meta.main のない旧 Node でも元の CLI を無条件にスキップしない。
if (import.meta.main !== false) {
  const { errors, violations } = checkHeadless();
  for (const error of errors) process.stderr.write(`check-cli-headless: ${error}\n`);
  if (violations.length) {
    process.stderr.write(
      "check-cli-headless: GUI framework dependencies found in headless crates:\n",
    );
    for (const violation of violations) process.stderr.write(`  ${violation}\n`);
  }
  if (errors.length || violations.length) {
    process.exitCode = 1;
  } else {
    process.stdout.write(
      `check-cli-headless: no GUI framework deps in ${HEADLESS_CRATES.length} headless crates\n`,
    );
  }
}
