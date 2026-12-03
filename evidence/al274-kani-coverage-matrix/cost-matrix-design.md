# 完全 cost matrix の設計

現行の [cost comparison](cost-comparison.md) は観測済み proof/group の記録である。完全 cost matrix は、同じ計測を異なる集計単位から参照し、欠測と未完了を保ったまま旧新の保証と費用を比較する設計とする。当初の design slice では新規計測をせず、既存値を補間しなかった。cost matrix completion slice では、この契約に従って controlled assurance-pack lane を 1 回実測し、測定不能な項目だけを `null` / `unmeasured` として残す。

## 行の識別と測定条件

| 行 | 主キーと必須情報 |
| --- | --- |
| Run | `run_id`、repo/SHA、依存 lock と runner revision、command・group/subset・順序、lane（local/Daily、canonical/post-revert/mutation/legacy）、OS/arch/native・WSL、CPU/RAM、Rust/Kani/CBMC 版、profile/features、並列度、制限時間・メモリ、cache の条件、evidence path |
| Attempt | `(run_id, member_id, attempt_index)`、proof/test/model の ID、検証対象、assurance kind、domain/bound/assume/stub と版、要求状態、verdict、失敗分類、開始/終了時刻、実測、メトリクスの計測範囲 |
| Aggregate | `(unit_type, unit_id, run_id または scenario_id)`、対象となる member ID の集合、収録済み attempt、欠測理由、verdict 内訳、集計方法、evidence path |
| Comparison | 旧新の行 ID、比較対象メトリクス、保証差（同等/部分重複/別）、環境差、`comparable` / `partial` / `not-comparable`、理由 |

Cache は依存・build・solver 相当の状態ごとに cold/warm/unknown と、再利用したものを記録する。復元後という理由だけで warm としない。スコープが分かる場合は setup/build/symex/solver を別計測し、proof wall time、lane wall time、peak RSS と混同しない。RSS には監視した process または process tree、測定単位と方法を添える。欠測は `null` と理由（未計測、未実施、記録なし）を残す。timeout/abort の経過と予算は attempt cost として保存し、完了時間に転記しない。

## 集計単位

| 単位 | 集計規則 |
| --- | --- |
| Proof | clean attempt の時間と peak RSS。再試行は別行とし、成功だけで失敗 attempt を上書きしない。 |
| Group | 同一実行中のメンバーを参照し、完了した proof の合計と観測した lane wall を区別する。runner の proof 最大 RSS は proof 群の観測最大であり、lane process tree の peak ではない。 |
| Property | Required の接続条件と assurance ごとのメンバーを列挙する。重複する run/attempt は一度だけ集計し、不足する条件と verdict を明示する。複数 group の別実行を一回の Property wall/RSS とみなさない。 |
| Assurance pack | 選択した Property と Required メンバーの和集合。同じ proof が複数 Property に対応しても二重計上しない。計測済み pack lane と、選択集合から算出した構成要素の費用は別欄。全員実測のない指標は完全集計にしない。 |
| Legacy inventory | 旧 whole-call が保証しようとした範囲、registry の扱い、実行/timeout/NotRun と費用を別列に残す。retire 候補は理由・代替証拠・未回収の保証を記録し、未承認の削除や Required 再分類は行わない。 |
| Mutation | 変更 ID、基準 SHA、期待 assertion、実測 verdict/cost、復元の同一性、post-revert run ID を別記録。失敗検出の費用は正常証明に足さず、復元後の計測も通常 run と二重計上しない。 |

合計に使う elapsed は同じ意味の互いに重複しない測定だけを足す。並列実行では lane wall を直接計測する。peak RSS は加算せず、同一測定範囲の最大値または直接測った lane peak を記録する。メンバーの RSS が一つでも不明なら観測分の最大と不足件数を示し、全体の上限とはしない。

## 比較と再実行コスト

`comparable` は対象メトリクスの定義と実行条件が揃い、比較する保証の範囲・強度が同等で、必要な計測が揃う場合とする。`partial` は一部の共通メンバーまたは共通指標のみ比較可能な場合で、母集団・欠測・保証差を示す。`not-comparable` は旧 whole-call の timeout と局所 proof 完了時間、未知 cache と既知 cold/warm、異なる測定範囲の RSS など、同じ指標として比較できない場合に用いる。異なる保証範囲でも費用の観測値を併記できるが、速度比を示して同等の証明とみなさない。

再実行は変更箇所から影響 Property と接続条件を求め、対応 member を重複なく選んだシナリオ単位で記録する。既知の clean/warm、cold、失敗からの再試行、mutation を伴う更新を分け、setup・通常 attempt・必要な再試行・復元後確認を内訳として残す。選択規則の設計は runner/Daily の実装変更を意味しない。集計が不足する場合は観測済み group を参照し、property/pack の実測欄は `null` のままとする。

## Controlled measurement implementation

cost matrix completion では、Run は `mise run measure-formal-cost` が起動した 1 回の assurance-pack lane、Attempt は runner が記録した proof ごとの実行、Aggregate は `cost-measurement.json` と coverage matrix の `cost_matrix`、Comparison は同 JSON/Markdown の managed section に記録する。runner の `assurance-pack` alias は legacy inventory を除く canonical local proof の選択単位であり、Property 個別の rerun group や未指定全件 lane の意味論を変えない。

lane process tree peak RSS、cache reuse、proptest/接続条件/legacy whole-call の同 lane cost、未実施 rerun scenario の lane wall time は、直接測定しない限り欠測とする。controlled measurement の member Pass を Property overall Pass へ転用しない。
