# Counterexample injection summary

- mutation_id: `c1-trailing-counterexample`
- injection: trailing-exact-complement の右辺から (= extra 0) を除去し、未消費 size entry があっても accepted と主張する偽 theorem に置換する
- raw result: `unknown`（Pass ではない）
- checker exit: `1`
- detection: solver は反例を sat と確定せず unknown を返したが、canonical checker は trailing-exact-complement=unsat を含む exact output を要求するため unknown を拒否し exit 1 で検出する。unknown/timeout/resource limit は Pass とみなさない
- pre-image SHA-256: `82b551fbd0588d706ab38c2c701de1a37f1fd845d20c3566249699c7174569bf`
- mutant SHA-256: `1dabdc0bc8e89ec384e35748ed25f0cf8472d8d474a5a1147c8a499e5990dd16`
- post-revert SHA-256: `82b551fbd0588d706ab38c2c701de1a37f1fd845d20c3566249699c7174569bf`
- byte-for-byte revert: `true`
