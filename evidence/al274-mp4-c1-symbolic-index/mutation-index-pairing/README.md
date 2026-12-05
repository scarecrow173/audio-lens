# C1-PC-OL1b index-pairing mutation

- mutation: production seam `append_chunk_map_entry` の `chunk_offsets[chunk_i]` を `chunk_offsets[0]` へ変更し、symbolic index と offset の pairing を壊す。
- before SHA-256: `912023fcfbd07334f9bd766b32fc34968709539043bb00197506306575bcac0a`
- mutated SHA-256: `dba4601b6b95574a8aaad219dde8bed820cbda88120e38dbb7bb7885471f1d60`
- reverted SHA-256: `912023fcfbd07334f9bd766b32fc34968709539043bb00197506306575bcac0a`
- byte-exact revert: `cmp -s crates/al-media/src/mp4.rs evidence/al274-mp4-c1-symbolic-index/mutation-index-pairing/mp4.rs.before` exit code `0`（`cmp-reverted.exitcode`）。
- mutation diff: `mutation.diff`。
- mutation lane: `../kani-mutation-index-pairing/verdict.json`。step harness は direct `append_chunk` proof のため Pass、terminal harness は symbolic index cases の assertion failure で Fail。timeout・compile error・unwinding assertion failure ではない。
