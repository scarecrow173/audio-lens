#!/usr/bin/env bash
set +e
root=$(pwd)
src=crates/al-media/src/mp4.rs
out=evidence/al274-mp4-finite-shape-cost/mutation-cursor-arithmetic
mkdir -p "$out/lane"
cp "$src" "$out/mp4.rs.before-mutation"
sha256sum "$src" | awk '{print $1}' > "$out/before.sha256"
python - <<'PY'
from pathlib import Path
p=Path('crates/al-media/src/mp4.rs')
s=p.read_text()
old='''        offset = offset
            .checked_add(u64::from(size))
            .ok_or_else(|| MediaError::malformed("chunk offset overflows"))?;'''
new='''        offset = chunk_offset
            .checked_add(u64::from(size))
            .ok_or_else(|| MediaError::malformed("chunk offset overflows"))?;'''
if s.count(old) != 1:
    raise SystemExit(f'mutation site count={s.count(old)}')
p.write_text(s.replace(old,new))
PY
sha256sum "$src" | awk '{print $1}' > "$out/mutated.sha256"
KANI_JOBS=1 AL_KANI_HARNESSES=mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact AL_KANI_TIMEOUT_MS=600000 AL_KANI_LOG_DIR="$out/lane" \
  mise run test-formal-kani > "$out/lane.txt" 2>&1
code=$?
echo "$code" > "$out/lane.exitcode"
cp "$out/mp4.rs.before-mutation" "$src"
sha256sum "$src" | awk '{print $1}' > "$out/reverted.sha256"
cmp -s "$out/mp4.rs.before-mutation" "$src"
echo $? > "$out/cmp.exitcode"
printf 'mutation_lane_exit=%s cmp_exit=%s\n' "$code" "$(cat "$out/cmp.exitcode")"
