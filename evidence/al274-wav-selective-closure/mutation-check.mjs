// 一時 mutation は必ず元 bytes に戻し、失敗 verdict と hash を保存する。

import { spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const root = "evidence/al274-wav-selective-closure";
const source = "crates/al-media/src/wav.rs";
const original = fs.readFileSync(source);
const text = original.toString("utf8");
const sha256 = (bytes) => crypto.createHash("sha256").update(bytes).digest("hex");
const before = sha256(original);
const mutations = [
  {
    id: "fmt-duplicate",
    harness: "wav_fmt_chunk_role_exact",
    from: 'b"fmt " if has_fmt =>',
    to: 'b"fmt " if !has_fmt =>',
  },
  {
    id: "fmt-presence",
    harness: "wav_fmt_required_chunks_exact",
    from: 'let fmt = fmt.ok_or("missing fmt chunk")?;',
    to: 'let fmt = fmt.ok_or("missing data chunk")?;',
  },
  {
    id: "writer-header",
    harness: "wav_writer_parameters_header_exact",
    from: "bytes[28..32].copy_from_slice(&self.byte_rate.to_le_bytes());",
    to: "bytes[28..32].copy_from_slice(&self.sample_rate.to_le_bytes());",
  },
  {
    id: "writer-padding",
    harness: "wav_writer_finish_sizes_exact",
    from: "let pad = data_len % 2;",
    to: "let pad = 0;",
  },
  {
    id: "writer-riff-size",
    harness: "wav_writer_finish_sizes_exact",
    from: "riff_size: (36 + data_len + pad) as u32,",
    to: "riff_size: (35 + data_len + pad) as u32,",
  },
];
const ledger = [];
for (const mutation of mutations) {
  if (text.split(mutation.from).length !== 2)
    throw new Error(`mutation anchor not unique: ${mutation.id}`);
  if (!fs.readFileSync(source).equals(original)) throw new Error("source changed before mutation");
  const logDir = `${root}/kani/mutation/${mutation.id}`;
  fs.mkdirSync(logDir, { recursive: true });
  const start = new Date().toISOString();
  let result;
  try {
    fs.writeFileSync(source, text.replace(mutation.from, mutation.to));
    const env = {
      ...process.env,
      AL_KANI_HARNESSES: mutation.harness,
      AL_KANI_TIMEOUT_MS: "600000",
      AL_KANI_LOG_DIR: logDir,
    };
    delete env.AL_KANI_HARNESS_GROUP;
    result = spawnSync("mise", ["run", "test-formal-kani"], {
      env,
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    });
    fs.writeFileSync(
      path.join(logDir, "command.txt"),
      `${result.stdout ?? ""}\n${result.stderr ?? ""}`,
    );
  } finally {
    fs.writeFileSync(source, original);
  }
  const after = sha256(fs.readFileSync(source));
  const verdict = JSON.parse(fs.readFileSync(path.join(logDir, "verdict.json"), "utf8"));
  const detail = verdict.details?.find((d) => d.harness === mutation.harness);
  const raw = fs.readFileSync(path.join(logDir, `kani-${mutation.harness}.txt`), "utf8");
  const detected =
    result.status === 1 &&
    verdict.verdict === "fail" &&
    detail?.bad === true &&
    detail.timedOut === false &&
    /^VERIFICATION:- FAILED\r?$/m.test(raw) &&
    /Status: FAILURE/.test(raw) &&
    /\*\* [1-9][0-9]* of [0-9]+ failed/.test(raw);
  ledger.push({
    ...mutation,
    started_at: start,
    ended_at: new Date().toISOString(),
    exit_code: result.status,
    detected,
    original_sha256: before,
    restored_sha256: after,
    byte_for_byte_revert: after === before && fs.readFileSync(source).equals(original),
    evidence_path: logDir,
  });
  fs.writeFileSync(`${root}/mutation-ledger.json`, `${JSON.stringify(ledger, null, 2)}\n`);
  console.log(`${mutation.id}: detected=${detected}, byte_for_byte_revert=${after === before}`);
  if (!detected || after !== before) process.exit(1);
}
