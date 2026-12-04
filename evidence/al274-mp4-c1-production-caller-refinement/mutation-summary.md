# MP4 C1 production caller adapter mutation summary

## c1-adapter-rejection-not-sticky

- mutation: `ChunkMapBuilder::append_chunk` が `append_chunk_samples` の error を `Rejected` へ collapse せず、`Building { samples, idx }` のまま継続する。
- command: `AL_KANI_HARNESS_GROUP=mp4-c1-caller-adapter AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR=evidence/al274-mp4-c1-production-caller-refinement/mutations/c1-adapter-rejection-not-sticky/kani mise run test-formal-kani`
- lane exit: 1、runner verdict: `fail`。
- detection: 両 harnessとも `VERIFICATION:- FAILED`。
  - step proof: `assertion failed: advanced == expected_advance`（error transition を Building として残す semantic mutationを exact complement で検出）。
  - terminal proof: sticky first-error assertion（valid 後続 chunk の後も最初の `chunk offset overflows` を返す契約）で検出。
- cost: lane 66151 ms / max RSS 4220476 KiB、step 55406 ms / 4220476 KiB、terminal 10745 ms / 395884 KiB。
- revert: pre-image SHA-256 `a900d0781572bdbd3930fa594edafe203fb48e8ff5fdc5ba33e7442e2192aac0`、mutant `0f16e09c7fe3f17e3fa26bdb363788fdbef4904711eb36fb154452a67fc3d034`、post-revert `a900d0781572bdbd3930fa594edafe203fb48e8ff5fdc5ba33e7442e2192aac0`。`cmp` exit 0 で byte-for-byte revert を確認。
- interpretation: runner error、compile error、timeout、unwinding assertion ではなく、対象 semantic assertion の verification failure を検出証拠とした。

詳細な machine-readable 記録は `mutations/c1-adapter-rejection-not-sticky/mutation.json`、raw log は同ディレクトリの `kani/` と `lane.txt`。
