# Kani loop-contract prototype notes（補助証拠）

canonical proof ではなく、direct production caller-loop induction の feasibility を分解した探索記録。どの結果も Pass として扱わない。

- `kani-proto.log`: 初期 caller-loop prototype。tuple push・checked add・idx progression・outer loop に近い形で CBMC/cadical の RSS が 10.6 GiB 超まで増えたため、検証完了前に探索を停止した。timeout/resource limit を Pass にしない。
- `push-nosolver.log`: 最小 Vec push loop contract prototype。raw-pointer layout hack を使っても `not enough arguments, inserting non-deterministic value` が出て sound な frame 表現にならなかった。35,916 program steps、1,502 VCCs（simplification 後 433）まで展開された。
- `push-one.log`, `push-raw.log`, `push-method.log`: solver attribute/harness選択の variant。verification verdict に到達しない compile-only/inconclusive output であり、Pass ではない。

分解: bottleneck は単一ではなく、(1) 動的 Vec length/content frame を safe Rust で表せない、(2) raw memory predicate/layout hackが必要、(3) allocation/reallocation pathのsymex爆発、(4) arbitrary-length quantification が CBMC SAT backend では bounded、の複合である。
