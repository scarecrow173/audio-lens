# Counterexample injection summary

- mutation_id: `c1-trailing-counterexample`
- injection: trailing-exact-complement の右辺から (= extra 0) を除去し、未消費 size entry があっても accepted と主張する偽 theorem に置換する
- raw result: `unknown`（Pass ではない）
- checker exit: `1`
- detection: solver は反例を sat と確定せず unknown を返したが、canonical checker は trailing-exact-complement=unsat を含む exact output を要求するため unknown を拒否し exit 1 で検出する。unknown/timeout/resource limit は Pass とみなさない
- pre-image SHA-256: `3db135b389e7ee56b1e06c6e4546eab709b814dad19dd8c52950ae681ccd2af6`
- mutant SHA-256: `30371af77a5fed04ac481e409345b8804bac845c82b3608592c701c1faaa3a5a`
- post-revert SHA-256: `3db135b389e7ee56b1e06c6e4546eab709b814dad19dd8c52950ae681ccd2af6`
- byte-for-byte revert: `true`
