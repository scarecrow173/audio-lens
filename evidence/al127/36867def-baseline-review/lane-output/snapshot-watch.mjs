import fs from "node:fs";
import path from "node:path";

const scratch = process.argv[2];
const outRoot = process.argv[3];
if (!scratch || !outRoot) {
  console.error("usage: node snapshot-watch.mjs <scratch-jobs-dir> <out-dir>");
  process.exit(2);
}
fs.mkdirSync(outRoot, { recursive: true });
const seen = new Map();

function walk(dir, out = []) {
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const entry of entries) {
    const p = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(p, out);
    else if (entry.isFile() && entry.name.endsWith(".json")) out.push(p);
  }
  return out;
}

function copyJsons() {
  let jobs;
  try {
    jobs = fs.readdirSync(scratch, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of jobs) {
    if (!entry.isDirectory() || !entry.name.startsWith("JOB-")) continue;
    const jobDir = path.join(scratch, entry.name);
    for (const file of walk(jobDir)) {
      let st;
      try {
        st = fs.statSync(file);
      } catch {
        continue;
      }
      const rel = path.relative(jobDir, file);
      const key = `${entry.name}/${rel}`;
      const sig = `${st.size}:${st.mtimeMs}`;
      if (seen.get(key) === sig) continue;
      const dest = path.join(outRoot, entry.name, rel);
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      try {
        fs.copyFileSync(file, dest);
        seen.set(key, sig);
      } catch {
        // The benchmark removes completed job directories; a transient copy
        // failure is retried on the next tick while the directory exists.
      }
    }
  }
}

copyJsons();
const timer = setInterval(copyJsons, 150);
process.on("SIGTERM", () => {
  clearInterval(timer);
  copyJsons();
  process.exit(0);
});
