---
id: "KNOW-7xWs8dSzCMG493oYPAwa8I"
type: "knowledge"
status: "confirmed"
lifecycle: "current"
knowledge_kind: "lesson"
title: "Media Parser 形式的検証: Kani 境界設計・solver 支配要因・stub/mutation の知見"
created: "2026-11-28"
updated: "2026-12-13"
owners: []
relations:
  source:
    - "https://github.com/scarecrow173/audio-lens/issues/256"
    - "https://github.com/scarecrow173/audio-lens/issues/274"
    - "https://github.com/scarecrow173/audio-lens/pull/275"
    - "https://github.com/scarecrow173/audio-lens/pull/276"
    - "https://github.com/scarecrow173/audio-lens/pull/281"
  changes:
    added: []
    modified: []
    deleted: []
    renamed: []
    moved: []
    generated: []
  implements: []
  implemented-by: []
  depends-on: []
  blocks: []
  supersedes: []
  superseded-by: []
  related: []
  refines: []
  refined-by: []
  derives-from: []
  derived-by: []
  verifies: []
  verified-by: []
  references: []
  defers: []
  deferred-by: []
---

# Media Parser 形式的検証の知見

本書は、AL#256 で導入された Media Parser の Kani/proptest 構成を、AL#274 で Property 起点の assurance pack へ再設計した過程で得られた知見をまとめる。証跡の正本は `evidence/al256/`、`evidence/al274/`、`evidence/al274-boundary/`、各 proof slice の `evidence/al274-*-proof/`、および consolidation matrix `evidence/al274-kani-coverage-matrix/` である。本書はそれらの内容を要約して自己完結させる。

## 基本原則: verdict と requirement を混ぜない

最も重要な運用知見は、Pass/Fail/NotRun/Unsupported と Required/Deferred/NotApplicable を別軸で扱うことである。

- Kani が timeout した proof は Fail ではないが Pass でもない。Required assurance は NotRun のまま残す。
- Kani 環境がない環境で lane が緑でも Unsupported であり、proof passではない。
- runner や CI job の exit 0 は orchestration の成功であり、個別 proof の `VERIFICATION:- SUCCESSFUL` と混同しない。
- CI green は統合レーンの成立を示すだけで、タイムアウトした symbolic proof の成立を意味しない。
- Property Tested は sampled assurance であり、Bounded Exhaustive local guarantee と同一視しない。

この区別がないと、「検証したい」という意図が「検証できた」という事実へすり替わる。AL#274 の再設計では、保証範囲と未証明領域を ledger に残すことを優先した。

## AL#256 の初期構成と限界

AL#256 では、WAV codec と MP4/AVI container を対象に、Kani proof、proptest、runner、証跡を導入した。当初の Kani 対象は、公開 API や writer output decode を比較的大きな単位で symbolic に呼ぶ whole-call/end-to-end proof が中心だった。

この構成では input-domain split によって signed/unsigned 入口や WAV/MP4/AVI の対象を分けても、多くの proof が実用予算内で verdict を返さなかった。baseline 時点の canonical 21 proof では、`detect_format_signature_rules` のみが Pass で、残り 20 件は 1500 秒/proof の canonical budget に到達した。1500 秒到達は proof の実効コストではなく timeout 到達である。

旧構成の限界は次である。

- whole-call proof は parser 全体の分岐、slice、allocation、panic machinery、formatting を同時に solver へ渡す。
- symbolic byte 列 48/64 byte でも、API 全体の制御フローを通すと solver state が急増する。
- writer output decode の symbolic round-trip は product contract として有用だが、Kani の bounded bitvector solving には重い。
- timeout を繰り返す proof は Required assurance として機能しない。実行可能でない証明は保証を与えない。

## PR #275: proof 分割だけでは不十分だった

PR #275 は旧 combined proof を入口と signature class 単位に分割し、対象を小さくする方向を取った。分割は timeout の観測と再現性の改善には有効だったが、whole-call symbolic proof という性質自体は残った。

得られた教訓は、分割の単位が「API や入力 class」では不十分で、「証明したい数学的性質」でなければならないことである。例えば `decode_wav` 全体を入力種別で分けても、chunk boundary、scan progress、range arithmetic、PCM conversion、diagnostic formatting が同一 proof に残る。これらは必要な oracle と支配要因が異なるため、Property 単位へ再構成する必要がある。

## PR #276: fmt/allocator stub ablation

PR #276 では、diagnostic formatting と allocation error path の stub が solver 到達性へ与える影響を測定した。知見は次である。

- `std::fmt::format` は diagnostic メッセージ構築のために展開され、memchr/PadAdapter などの経路を solver state に持ち込む。
- `fmt_format_empty` stub は、Result や error reason 文字列を oracle が検査しない proof では到達性を改善する。
- ただし、この stub は formatting 自体の panic、allocation、message 長依存の挙動を証明対象から外す。したがって無条件の等価性は主張できない。
- WAV の 2 件の no-panic harness で採用されたのは、proof が diagnostic 文字列を検査しない場合に限る条件付き保証である。canonical な verdict には至らず、保証は依然として NotRun/timeout の whole-call proof に留まる。
- allocation failure stub は、メモリ確保失敗の semantics を変えてしまうため却下された。mp4 writer fmt stub も採用されなかった。

教訓は、stub は「速くするための便宜」ではなく、証明範囲を変更する仕様操作として扱うことである。採用時には、置換が oracle と無関係である理由、除外した範囲、実用的効果を明記しなければならない。

## PR #281: WAV-RANGE-008 の solver 実験

open draft PR #281 は main に統合されていないが、WAV-RANGE-008 の range arithmetic を local proof 化する最初の実験として重要である。この PR は valid proof が 300 秒 budget 内に完走しなかったため Required NotRun のまま draft とされた。

実験では、production `read_wav_range` が呼ぶ pure arithmetic helper を導入し、valid/invalid exact complement を検査した。invalid proof は数秒で Pass し、`total_frames` を壊す mutation を exit 1 / `VERIFICATION:- FAILED` で検出した。一方 valid proof は 300012 ms で timeoutした。

試されたものは次である。

- native multiplication のままの検査。
- constructive reparameterization。
- endpoint subtraction。
- shift/add linear expansion。
- branchless mask。
- assert/assume による local lemma decomposition。
- CaDiCaL / Kissat / Bitwuzla / Z3 の solver 比較。

これらでも exact u32×u16 multiplication monotonicity/containment は 300 秒 budget 内に完走しなかった。原因は製品欠陥の観測ではなく、bitvector solver における非線形乗算と広い整数領域の組合せが支配要因だったと整理されている。peak memory の systematic な証拠は得られず、timeout 中の RSS 観測を proof 完了コストとして扱わなかった。

教訓は次である。

- 「valid direction」と「invalid direction」は同じ Property でも solver cost が大きく異なる。
- invalid の mutation 検出ができても、valid exact proof が timeout なら Required assurance は成立しない。
- solver 変更や lemma 分解は戦術であり、Property 境界の設計とは別である。timeout が続く場合は、入力領域の意味的分解や独立 oracle の形を再設計する。
- timeout を長くするだけでは Required proof にならない。実用予算内で完了する形が assurance の一部である。
- 全 bit 幅 symbolic の変数除数除算・乗算の入出力関係は、bit-blast CDCL SAT(cadical)では構造的に hard であり、assertion 数を減らしても支配 cost は変わらない。AVI-TIME-004 clock advance では 600 秒 timeout 2 連続のあと、solver を bitwuzla へ替えるだけで同じ入力領域・oracle のまま数秒で完了した。solver 選択は保証を弱めない実行技術であり、`#[kani::solver(bitwuzla)]` attribute で harness ごとに宣言できる。ただし mutation 検出時は production/oracle の式一致が崩れ、solver が非線形 modular 算術の反例探索を実際に行うため、unmutated proof より cost が大きくなる。

## main 統合済み proof slice 群の知見

PR #282 以降、WAV range、chunk scan、PCM layout scalar validation、format signature、MP4 box/scan/table chunk-map/PCM declaration/PCM extraction scalar/stream-copy、AVI chunk/movi/stream/strf/wb/timing arithmetic の local proof が段階的に統合された。現行 registry は canonical harness 247 件（local proof 228 件、legacy inventory 19 件）である。`header_reads_valid_ranges_slice_exact` と `header_reads_invalid_ranges_error` は WAV-RANGE-008 の exact replacement へ置き換えられて退役した。

主な local proof の最新の非 mutation pass evidence は、概ね次の範囲にある。

- 多くの固定長分類・header extraction proof: 約 5〜21 秒、peak RSS 約 250〜500 MiB。
- scan/collection/composition proof: 約 8〜25 秒、peak RSS 約 300〜500 MiB。
- `avi_audio_wb_concatenation_bounded_exact`: 約 40 秒、peak RSS 約 823 MiB。

これらは予算内で完了しているが、公開 API 全体 no-panic の証明ではない。各 proof は宣言した symbolic scalar、固定長 prefix、または小さい有限列の範囲で成立する local guarantee である。

### production helper と expected model

有効だったのは、production pure helper または production decision step を直接呼び、独立した expected model/oracle と比較する形である。例えば、stream kind classification、strl entry classification、strf capture ordering、movi scan collection は、production の分類・選択・停止 semantics と独立 oracle の一致を検査する。

この形には 2 つの利点がある。

- proof が production code に対して True to the Code を保つ。
- product 契約が変わったとき、harness の copy ではなく production helper と expected model の差として検出できる。

一方、expected model 自身が production と同じ誤りを写す危険がある。そのため、product contract を日本語/表形式で先に固定し、mutation による検出能力を確認する必要がある。

WAV-RIFF-002 はこの形の最小例である。production `wav_layout` が呼ぶ scalar helper を対象に full u32/full u64 の入力全域を使い、`kani::assume` なしで exact complement を示せた。post-revert canonical lane は 5.867 秒・max RSS 257712 KiB で、subtraction offset を壊す mutation を `VERIFICATION:- FAILED` で検出した。小さい pure arithmetic seam では、入力分割や stub へ進む前に full scalar domain を直接試す価値がある。

### small scan model と Bound

WAV/MP4 scan、AVI movi collection、strh presence、strf capture、wb concatenation では、任意長ではなく 3 要素程度の small model を使う。これは証明の弱さではなく、bounded exactness の明示的な境界である。

small modelで証明できるのは、step semantics、strict progress、first error stop、ordering、collect/skip/stop の組合せである。証明できないのは、無制限 iteration termination、4件以上の列、実 `Vec` の任意長 accumulation、深い nested walker である。この残りを未証明として残すことが、bounded proof を公開 API 全体へ誤用しない鍵である。

MP4 table chunk-map slice では、`stsc.len` や chunk 数を symbolic にした dynamic vector shape が solver/symex メモリを爆発させた。入力値域を狭める代わりに、length/chunk/shape を const な structural split に分け、union が同じ cross product を覆う形が有効だった。また `#[kani::unwind]` を実到達反復より大きく取ると、到達不能な追加 iteration の guarded `Vec::push` が分岐を増やす。unwinding assertion を残したまま、最大反復へ合わせた最小 bound を使う。

同じ slice の direct multi-chunk materialization は、input bitwidth、oracle、Vec length、shape を個別に絞った診断でも 2chunk×2sample で memory budget を超えた。これを製品反例と混同せず、behavior-preserving な production seam として chunk 単位 helper を抽出し、helper exact proof と最小 end-to-end composition proof に分解した。multi-chunk end-to-end materialization は Pass を主張せず explicit residual NotRun に残す。

MP4 PCM extraction scalar sliceでも同じ分解を使った。`extract_sample_bytes` 全体や
`decode_pcm_bytes` 全体ではなく、sample byte range 判定と 1 sample の integer wire-byte
conversionだけを production seam に抽出し、full scalar widthと fixed byte storageで独立
oracleと照合した。整数 conversion では符号拡張と unsigned centering を実装と別形の oracleで
計算することが重要で、productionと同じ式を写した self-proof にしない。

続く stream-copy slice では、production `extract_sample_bytes` を直接呼ぶ 3 entry bounded
model で filter/decode-order copy/first-error precedence を検査した。ここでは入力領域を狭めずに、
harness 側の比較実装が solver cost の主体になることを確認した。`array.map` や slice/string equalityは
Kani では loop/memcmp として展開され、production loop の unwind bound と衝突する。代表配列の
explicit construction と fixed-position byte comparison は oracle を弱めずにこの overhead を除く
有効な形だった。それでも dynamic Vec concatenation、4+ entries、float conversion、frame alignmentは
local proof へ転用せず residual NotRun として残す。

続く decode validation/ordering slice では、validation を private pure seam へ分け、symbolic shape selector を持つ stream proofが width8 でも 5 分・5.1 GiB を超えることを確認した。入力を `kani::assume` で絞る代わりに、ordering/interleaving の代表境界を width ごとの fixed stereo/two-frame stream へ structural split すると production `decode_pcm_bytes` を直接呼ぶ proof が実用予算内へ収まった。mono、3+ channel、他 frame 数、任意長 stream は証明済みにしない。

WAV integer PCM conversion slice でも同じ functional-core 分解を使った。`decode_samples` 全体や public decoder ではなく、u8 unsigned offset binary と s16/s24/s32 little-endian signed integer conversion を width ごとの production scalar helper へ抽出し、fixed byte storage の全 bit pattern を独立 oracle と照合した。重要なのは、u8 centering と 24-bit sign extension を production と別形の bit/weight oracleで構成することである。24-bit sign extension を除去する mutation は width24 proof だけが検出し、width8/16/32 proofが無関係に Pass したため、ownership も確認できる。float conversion、writer encode、frame interleaving、Vec decode、parser integration はこの local proof へ転用しない。

WAV float conversion slice では、同じ seam で f32/f64 wire byte conversion を production scalar helper へ抽出した。f64 は `{from,to}_bytes` の bit 保存意味論に乗るため NaN payload を含む全 bit pattern で exact equality を示せるが、f32 は `f64` widening が NaN sign/quiet bit/payload を exact に固定しない。したがって f32 proof は非 NaN input の widened output bits を integer oracleで exact equalityし、NaN input では NaN classification だけを検査する。これは証明の弱体化ではなく、Rust semantics 上主張できる範囲の分離である。byte order反転 mutation は float32 proof だけが検出し、writer encode、frame interleaving、Vec decode、parser integration は残る。

writer integer encode では、production の `round` / `clamp` / cast を繰り返す代わりに、binary64 仮数の半単位 bit と符号別端点から期待値を算出した。出力 byte を位置ごとの重みで復元すれば、符号付き整数との等値で幅内の全 byte を確定できる。これにより `f64` の全 bit pattern を分割せずに 3 幅で実走し、S24 の byte 抽出位置をずらす mutation を検出した（`evidence/al274-wav-writer-integer-encode-proof/`）。同じ方法で float writer の NaN payload/sign や writer/reader の合成を証明したわけではない。

writer float encode では、independent oracle が binary64 の仮数の商・余りから
ties-to-even を判定し、binary32 の非 NaN 出力を求める。丸めの桁上がりで
subnormal から normal、および有限値から無限大への境界も検査できる。
Float32 の NaN は分類のみ、Float64 は算術変換を伴わない局所ワイヤ同一性と
した。入力領域を分割せず 2 proof が予算内で完了し、各 writer 関数の byte 順
反転を検出した（`evidence/al274-wav-writer-float-encode-proof/`）。
これらの局所 proof から、writer 全体の NaN ビット保存や round-trip 合成は導かない。

MP4 float decode では幅ごとに `bool` を symbolic にし、両 endian を単一 proof で検査した。
oracle は byte の桁重みと IEEE 754 の整数演算で構成し、f64 は全 wire bits、
f32 は非 NaN の全 widened bits と NaN 分類を照合した。両幅の big-endian 分岐を
little-endian 読み取りに置き換えると、それぞれの proof が失敗した。
f32 NaN のビット保存や float の container integration は未証明である。
[実測と境界](../../evidence/al274-mp4-pcm-float-conversion-proof/verification.md)。

float stream の順序は、scalar の全 wire bits とは別の入力軸で検査する。
`mp4-pcm-decode` の幅別 2 proof は、fixed stereo/two-frame の各 wire byte を
独立な有限 alphabet とし、座標から算出した開始 offset で値を照合する。
NaN は位置ごとの分類しか比較しないため、NaN 同士の交換を区別しない。
production の float sample 順反転を検出したが、別形状や parser 統合には外挿しない。
[ms/RSS の実測と再実行方法](../../evidence/al274-mp4-pcm-float-order-proof/verification.md)。

### AVI の partial proof は Property 全体 Pass にしない

AVI では、tag、entry decision、scan collection、stream kind、strh declaration、strh presence、video/audio strf declaration、strf capture、wb concatenation、start tick、packet clock advance、stream clock state composition、2 packet stream clock accumulation の local proof が個別に Pass している。しかし、AVI-STREAM-002、AVI-MOVI-003、AVI-TIME-004、AVI-PCM-005 の Property 全体はまだ Pass としない。

理由は、残っている未証明領域が Property の核心を含むからである。

- AVI-MOVI-003: body boundary/lifetime composition、任意長 scan、実 Vec accumulation。
- AVI-STREAM-002: 任意長 nested walker、複数 strl、完全な declaration correspondence。
- AVI-TIME-004: 任意長 packet 列の accumulation invariant・termination/overflow invariant、stream separation/interleaving、PCM/parser integration。1 packet の商・剰余・remainder carry・i64 受理/拒否 complement、初期 state、返却 pre-tick、post-state checked_add を含む 1 packet state composition と、同一 stream clock への 2 packet 逐次適用の bounded accumulation（閉形式の結合除算との照合・error precedence・post-remainder 正規化）は proof 済み。
- AVI-PCM-005: PCM conversion semantics、任意長 copy、dynamic Vec。

個別 proof の Pass は積み上がった証拠として記録するが、Property 単位の verdict は残りの必要条件が揃うまで NotRun を維持する。

## Mutation による検出能力

新しい local proof では、意図的 mutation に対する検出 evidence が繰り返し確認された。代表的な結果は次である。

- WAV range invalid proof: `total_frames` を壊す mutationを `VERIFICATION:- FAILED` で検出。
- WAV chunk boundary/scan: padding/scan progression mutation を検出。ただし mutation の対象によっては片方の proof だけが検出する。
- MP4 box header/scan、AVI chunk: 対応する boundary mutationを検出。
- AVI movi tag/entry/scan、stream kind、strh/strf declaration/capture/presence、wb concatenation、stream start tick、stream clock state composition: 対象 mutation を検出。
- 一部 mutation では無関係な proof が Pass し、mutation の意味が限定的であることが分かる。これは失敗ではなく、mutation が「どの oracle を壊したか」を明確にする材料である。

mutation evidence が重要なのは、proof が単に何も検査していない状態で緑になることを防ぐためである。特に exact complement、first error stop、ordering、copy exactness は、mutation で oracle が反応することを確認しないと保証の検出能力を主張できない。

## spike harness と正式 proof の分離

`spike_` 12 件は runner registryの canonical 247 件に含まれない。spike は ablation、solver 実験、no-stub baseline、stub 組合せの比較に使う。正式 proof と同じ表に混ぜると、採用済み保証と実験結果の区別が失われる。

分離の運用は次である。

- canonical: assurance pack または legacy inventory として verdict/cost を管理する。
- spike: 実験条件、採用/却下、理由を記録する。
- proptest: sampled assurance の baseline として継続実行する。

## 境界設計の判断理由

AL#274 で採用された方向は、whole-call proof を直ちに捨てるのではなく、Required assurance を Property 単位の local proof へ移し、legacy proof を inventory として残すことである。

理由は次である。

- 公開 API の symbolic no-panic proof は、実用予算内に完走しないため Required assurance として機能しない。
- しかし、timeout evidence は過去の試行と支配要因を示す記録として価値がある。
- round-trip/corruption/partial ingest は proptest が適しており、Kani に置き換える必要はない。
- Kani が強いのは、純粋算術、境界、分類、短い合成の exact complement である。
- local proof が増えるほど、保証範囲・assumption・Bound・residual risk の ledger が必要になる。

MP4 PCM の例では、scalar/copy/validation の proof が Pass しても、前段の出力が
後段の事前条件を満たす証拠と、先頭 PCM の parser 選択の証拠がなければ Property は
NotRun のままである。[接続条件 C1–C6](../../evidence/al274-mp4-pcm-extract-boundary/boundary-analysis.md)
は各段の仮定と実装の対応を分ける。C1/C2/C5 connection closure では、iterator/whole loop を
直接広げるのではなく、production seam の 1 step/prefix transition を Kani で証明し、任意長合成は
documented induction、4+ entries/multi-chunk/大容量は deterministic parser oracle に分けた。
この induction は machine-checked theorem ではないため Property overall は NotRun のままである。
precision conversion における f32 NaN sign/payload/quiet bit の変化のような Accepted residual は、Required な接続の未実施と区別する。

C1 production caller adapter では、outer loop 内の mutable prefix/idx と `?` early return を consuming state machine へ集約すると、1 transition を arbitrary prefix で直接検査できる。ただし、同じ proof に terminal/finish/sticky branchまで畳み込むと enum の Vec/error move が symex を急増させた。今回は arbitrary-prefix step と bounded terminal contract を分け、step は約 109 秒・5.08 GB 級、terminal は約 22 秒・2.38 GB 級だった。adapter refinement が Passしても outer loop 任意長合成や direct loop frame invariant は未証明である。

fixed 2-entry first PCM selection では、scan 自体の bound より固定 4-byte fourcc 比較の
builtin 展開が支配し、`#[kani::unwind(5)]` が必要だった。post-revert canonical lane は
約 9.9 秒・peak RSS 約 339 MiB で、先頭 entry skip mutation を `index == 0` の反例で検出した。
small scan でも、対象 loop 以外の固定長比較を unwinding budget の設計へ含める。

fixed 3-entry first PCM selection では、同じ full scalar declaration domainでも proof-local oracleの
三分岐を増やすだけでなく、len2では通る先頭 2 entry制限 mutationを `(None,None,Some(_))` 領域で
検出できる。post-revert canonical laneは 22.815 秒・peak RSS 316368 KiBで、scan制限 mutationは
third-entry branchの `expect` failureを伴う `VERIFICATION:- FAILED` になった。len3 Passを
len4以降や任意長Vecの証明へ一般化しない。

bounded-length first PCM selection（prefix 長 0..=4）では、長さごとの proof を足す代わりに
symbolic length の exact reparameterization（`u8 % 5`）で全 prefix を 1 harness にまとめた。
post-revert canonical lane は 183.377 秒・peak RSS 1259756 KiB で、先頭 3 entry 制限 mutation
（`.take(3)`）を長さ 4 prefix の exact-complement assertion（`expected[j].is_none()`）で検出した。
bounded prefix の Pass を長さ 5 以降や任意長 Vec の証明へ一般化しない。

bounded-length-6 first PCM selection（prefix 長 0..=6）では、同じ fixed-array + symbolic length
reparameterization（`u8 % 7`、unwind 14）を bound 6 へ拡張した。post-revert canonical lane は
59.076 秒・peak RSS 1968808 KiB で、bounded-length proof の prefix 0..=4 では検出できない
先頭 5 entry 制限 mutation（`.take(5)`）を長さ 6 prefix の `expected[j].is_none()` で検出した。
動的 `Vec<SoundEntry>` 構築（`(0..len).map(..).collect()`）・unwind 20・bound 8 の組合せは
初回試行で cbmc peak RSS が 4 GiB 予算を大きく超過（20 GiB 超）したため採用せず、
fixed-array の proven pattern を小さい bound で拡張する方が cost 予算内に収まる。動的 Vec 表現上の
scan や任意長 Vec は別 slice の対象として残す。

bounded-length-8 first PCM selection（prefix 長 0..=8）では、同じ fixed-array + symbolic length
reparameterization（`u8 % 9`、unwind 18）を bound 8 へ拡張した。post-revert canonical lane は
410.693 秒・peak RSS 3028448 KiB で、bounded-length-6 proof の prefix 0..=6 では検出できない
先頭 7 entry 制限 mutation（`.take(7)`）を長さ 8 prefix の `expected[j].is_none()` で検出した。
長さ 9 以降と任意長 Vec・動的 Vec 表現上の scan は引き続き未証明である。

bounded-length-12 tail-window first PCM selection（len 9..=12、positions 8..=11 symbolic、len8 との
union で prefix 長 0..=12）では、fixed-array の機械的拡張を避けて Input Domain を first-match position と
prefix 長で分割した。重要な実測補正として、scan proof の memory/solver cost は symbolic entry 数ではなく
scan iteration 数 × symbolic len case 数の loop state merging（と dead unroll）に支配される。
len 0..=12（13 case）・unwind 26 の初期設計は peak RSS 約 4.3 GiB で 4 GiB 予算を超過したが、
len を 9..=12（4 case、`9 + u8 % 4`）へ絞り len ≤ 8 を len8 proof の分担領域とし、unwind を
実 iteration 上限に近い 15 へ絞る再分割で、post-revert canonical lane 208.814 秒・peak RSS 2839156 KiB
（len8 の 2.9 GiB 以下）へ収まった。coverage は oracle・契約を弱めず入力域の再分割だけで維持した。
検出 mutation は len8 では検出できない先頭 8 entry 制限（`.take(8)`）で、len 9..=12 prefix の
positions 8..=11 が唯一の PCM declaration の領域で `expected[j].is_none()` が破れる。
また同一 proof・同一 byte（VCC 数同一）でも solver time は machine contention で大きく変動し、
pre-mutation lane は 412.422 秒、post-revert lane は 208.814 秒だった。初期の len 0..=12 設計では
contention 下で 600 秒 timeout、無競合に近い再測で 194.635 秒 Pass と 3 倍の差が出た。
solver は memory bandwidth 敏感なので、canonical evidence 採取時の環境負荷と timeout 判定の関係に注意し、
RSS と verdict を budget 判定の主根拠にする。長さ 13 以降と任意長 Vec・動的 Vec 表現上の scan は
引き続き未証明である。

bounded-length-16 tail-window first PCM selection（len 13..=16、positions 12..=15 symbolic、
len8/len12-tail との union で prefix 長 0..=16）では、len12-tail と同じ cost-decomposition 手法を
次の frontier へ適用した。positions 0..=11 を concrete 非 PCM filler、positions 12..=15 を symbolic
entry とし、len を `13 + u8 % 4` の exact reparameterization（4 case）で固定する。cost モデル
（scan iteration 数 × symbolic len case 数）では本 proof は高々 16 iteration × 4 case で、
len8 proof（8 iteration × 9 case）と同程度の見込みであり 4 GiB 予算内に収める設計とした。
unwind は実 iteration 上限に近い 19（len12-tail の +3 余裕則を踏襲）とする。
検出 mutation は既存 proof が検出できない先頭 12 entry 制限（`.take(12)`）で、len 13..=16 prefix の
positions 12..=15 が唯一の PCM declaration の領域で `expected[j].is_none()` が破れる。
長さ 17 以降と任意長 Vec・動的 Vec 表現上の scan は引き続き未証明である。

bounded-length-18/19/20 tail-window first PCM selection（len18: prefix 長 17..=18・positions 16..=17
symbolic、len19: prefix 長 19・position 18 symbolic、len20: prefix 長 20・position 19 symbolic）では、
len16-tail と同じ cost-decomposition 手法を frontier へ適用したが、budget 駆動の再分割が 1 段多く
必要だった。len16-tail の peak RSS 3944700 KiB（4 GiB 予算の約 94%）を踏まえ、len17..=20 を
len18（len case 2 × symbolic position 2）と len19..=20 統合 1 proof（len case 2 × symbolic position 2、
`19 + u8 % 2`、unwind 23）の 2 proof 構成で試行した。len18 は 199.658 秒・peak RSS 3598288 KiB で
Pass したが、統合 len20 proof は検証自体は SUCCESSFUL（187.679 秒）であったものの peak RSS
4436856 KiB で 4 GiB 予算を超過した。budget 超過を Pass にしない契約に従い、len19..=20 を
singleton len × symbolic position 1 の 2 proof へ再分割したところ、len19 は 61.067 秒・peak RSS
681088 KiB、len20 は 62.969 秒・peak RSS 713788 KiB と桁違いに縮小した。この実測は cost モデルを
精緻化する: scan proof の memory/solver cost は scan iteration 数だけでなく、symbolic entry instance
数（symbolic len case 数 × symbolic position 数）に強く支配され、iteration 増分（18→20）より
symbolic entry の削減（4→1 instance/position あたり）が RSS を大きく下げる。検出 mutation は
既存 proof が検出できない先頭 16 entry 制限（`.take(16)`）で、len 17..=20 prefix の positions
16..=19 が唯一の PCM declaration の領域で `expected[j].is_none()` が破れる。len 20 で
first-match position 18 の入力は scan が position 18 で止まるため len19 proof の witness と
同じ出力を与える点も coverage union の根拠として記録した。長さ 21 以降と任意長 Vec・動的 Vec
表現上の scan は引き続き未証明である。

bounded-length-21/22/23/24 tail-window first PCM selection（各 len は singleton prefix 長、
position 20..=23 がそれぞれ唯一の symbolic entry）では、前 slice の精緻化 cost model
（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が支配的）に従い、
len19/20 と同じ singleton len × symbolic position 1 分割を維持したまま frontier を len 24 まで
延伸した。scan iteration は 21..=24 へ増えるが symbolic entry instance は 1 のままであり、
各 proof の post-revert 実測は 4 GiB 予算内に収まった（実測値は
[evidence](../../evidence/al274-mp4-pcm-first-selection-bounded-len24/verification.md) を参照）。
検出 mutation は既存 proof が検出できない先頭 20 entry 制限（`.take(20)`）で、len 21..=24
prefix の positions 20..=23 が唯一の PCM declaration の領域で `expected[j].is_none()` が
破れる。len N で first-match position N-2 の入力は scan がその位置で止まるため len N-1
proof の witness と同じ出力を与える点も coverage union の根拠である。長さ 25 以降と任意長
Vec・動的 Vec 表現上の scan は引き続き未証明である。

bounded-length-25/26/27/28/29/30/31/32 tail-window first PCM selection（各 len は
singleton prefix 長、position 24..=31 がそれぞれ唯一の symbolic entry）では、前 slice の
精緻化 cost model（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が
支配的）に従い、len19/20 と同じ singleton len × symbolic position 1 分割を維持したまま
frontier を len 32 まで延伸した。scan iteration は 25..=32 へ増えるが symbolic entry
instance は 1 のままであり、各 proof の post-revert 実測は 4 GiB 予算内に収まった（実測値は
[evidence](../../evidence/al274-mp4-pcm-first-selection-bounded-len32/verification.md) を参照）。
検出 mutation は既存 proof が検出できない先頭 24 entry 制限（`.take(24)`）で、len 25..=32
prefix の positions 24..=31 が唯一の PCM declaration の領域で `expected[j].is_none()` が
破れる。len N で first-match position N-2 の入力は scan がその位置で止まるため len N-1
proof の witness と同じ出力を与える点も coverage union の根拠である。長さ 33 以降と任意長
Vec・動的 Vec 表現上の scan は引き続き未証明である。

bounded-length-33/34/35/36/37/38/39/40 tail-window first PCM selection（各 len は
singleton prefix 長、position 32..=39 がそれぞれ唯一の symbolic entry）では、前 slice の
精緻化 cost model（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が
支配的）に従い、len19/20 と同じ singleton len × symbolic position 1 分割を維持したまま
frontier を len 40 まで延伸した。scan iteration は 33..=40 へ増えるが symbolic entry
instance は 1 のままであり、各 proof の post-revert 実測は 4 GiB 予算内に収まった（実測値は
[evidence](../../evidence/al274-mp4-pcm-first-selection-bounded-len40/verification.md) を参照）。
検出 mutation は既存 proof が検出できない先頭 32 entry 制限（`.take(32)`）で、len 33..=40
prefix の positions 32..=39 が唯一の PCM declaration の領域で `expected[j].is_none()` が
破れる。len N で first-match position N-2 の入力は scan がその位置で止まるため len N-1
proof の witness と同じ出力を与える点も coverage union の根拠である。長さ 41 以降と任意長
Vec・動的 Vec 表現上の scan は引き続き未証明である。

bounded-length-41/42/43/44/45/46/47/48 tail-window first PCM selection（各 len は
singleton prefix 長、position 40..=47 がそれぞれ唯一の symbolic entry）では、前 slice の
精緻化 cost model（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が
支配的）に従い、len19/20 と同じ singleton len × symbolic position 1 分割を維持したまま
frontier を len 48 まで延伸した。scan iteration は 41..=48 へ増えるが symbolic entry
instance は 1 のままであり、各 proof の post-revert 実測は 4 GiB 予算内に収まった（実測値は
[evidence](../../evidence/al274-mp4-pcm-first-selection-bounded-len48/verification.md) を参照）。
検出 mutation は既存 proof が検出できない先頭 40 entry 制限（`.take(40)`）で、len 41..=48
prefix の positions 40..=47 が唯一の PCM declaration の領域で `expected[j].is_none()` が
破れる。len N で first-match position N-2 の入力は scan がその位置で止まるため len N-1
proof の witness と同じ出力を与える点も coverage union の根拠である。長さ 49 以降と任意長
Vec・動的 Vec 表現上の scan は引き続き未証明である。

bounded-length-49/50/51/52/53/54/55/56 tail-window first PCM selection（各 len は
singleton prefix 長、position 48..=55 がそれぞれ唯一の symbolic entry）では、前 slice の
精緻化 cost model（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が
支配的）に従い、len19/20 と同じ singleton len × symbolic position 1 分割を維持したまま
frontier を len 56 まで延伸した。scan iteration は 49..=56 へ増えるが symbolic entry
instance は 1 のままであり、各 proof の post-revert 実測は 4 GiB 予算内に収まった（実測値は
[evidence](../../evidence/al274-mp4-pcm-first-selection-bounded-len56/verification.md) を参照）。
検出 mutation は既存 proof が検出できない先頭 48 entry 制限（`.take(48)`）で、len 49..=56
prefix の positions 48..=55 が唯一の PCM declaration の領域で `expected[j].is_none()` が
破れる。len N で first-match position N-2 の入力は scan がその位置で止まるため len N-1
proof の witness と同じ出力を与える点も coverage union の根拠である。長さ 57 以降と任意長
Vec・動的 Vec 表現上の scan は引き続き未証明である。

bounded-length-57/58/59/60/61/62/63/64 tail-window first PCM selection（各 len は
singleton prefix 長、position 56..=63 がそれぞれ唯一の symbolic entry）では、前 slice の
精緻化 cost model（symbolic entry instance 数 = symbolic len case 数 × symbolic position 数が
支配的）に従い、len19/20 と同じ singleton len × symbolic position 1 分割を維持したまま
frontier を len 64 まで延伸した。scan iteration は 57..=64 へ増えるが symbolic entry
instance は 1 のままであり、各 proof の post-revert 実測は 4 GiB 予算内に収まった（実測値は
[evidence](../../evidence/al274-mp4-pcm-first-selection-bounded-len64/verification.md) を参照）。
検出 mutation は既存 proof が検出できない先頭 56 entry 制限（`.take(56)`）で、len 57..=64
prefix の positions 56..=63 が唯一の PCM declaration の領域で `expected[j].is_none()` が
破れる。len N で first-match position N-2 の入力は scan がその位置で止まるため len N-1
proof の witness と同じ出力を与える点も coverage union の根拠である。長さ 65 以降と任意長
Vec・動的 Vec 表現上の scan は引き続き未証明である。

len 65..=72 への tail-window 延伸を試みたが、singleton-len × symbolic position 1 分割でも
cost model の前提が崩れた。len 64 の post-revert RSS 約 2.91 GB に対し、len 65 の canary は
verification SUCCESSFUL のまま peak RSS 5043516 KiB（約 4.81 GiB）、len 66 は 5161788 KiB、
len 72 は 5800380 KiB（約 5.53 GiB）を記録し、いずれも 4194304 KiB の RSS 予算を超過した。
len 64→65 の 1 entry 増で約 2.1 GB の段差があり、symbolic entry instance 数一定でも solver の
探索状態が phase transition を起こす。したがって len 範囲の縮小では len 65 単体でも予算を
満たせず、tail-window 系のこれ以上の frontier 延伸は現行 proof 形状では実質的に閉じている。
この実測を受け、次の C6 slice は first-match scan ではなく pcm_tracks filter の
per-track predicate（first PCM declaration の存在とその layout の capability supported の
合成、prefix 長 0..=4）を対象にした `mp4_pcm_track_inclusion_bounded_exact` を追加した。
first-match と capability を個別に証明する既存 proof では検出できない、capability guard
反転や first-match 順序への依存差を独立 oracle で照合する。post-revert 実測は約 30 秒・
peak RSS 約 1.13 GiB で、`pcm_supported_width` の zero-channel/zero-rate guard を `||` から
`&&` へ変える mutation を assertion failure で検出した（実測値は
[evidence](../../evidence/al274-mp4-pcm-track-inclusion-proof/verification.md) を参照）。
track 列挙を越える filter 振る舞い、prefix 長 5 以降、任意長 Vec、parser integration
whole-call は引き続き未証明である。

C6 以外の残 Required/NotRun を監査した slice では、WAV-PCM-CONV-007 の production
`decode_samples` stream-order 合成を対象にした `wav-pcm-stream-order` group 6 proof
（`wav_decode_samples_stream_order_{width8,width16,width24,width32,float32,float64}_bounded_exact`）
を追加した。scalar conversion proof が所有する per-sample 全 bit pattern に対し、本 group は
固定 stereo 2 frame（4 samples）× 6 layout の alphabet byte domain で `samples[i]` の
wire 位置対応・`sample_format`/`codec`・frame 境界違反の mid-frame 拒否を独立 oracle と照合する。
post-revert 実測は group 合計約 119 秒・max observed RSS 635888 KiB で、`decode_samples` の
s16 dispatch byte order を `[raw[0], raw[1]]` から `[raw[1], raw[0]]` へ反転する mutation を
width16 proof が `assertion failed: samples[i].to_bits() == bits` で検出した（scalar proof は
helper を直接呼ぶため検出できない合成層の defect）。実測値は
[evidence](../../evidence/al274-wav-pcm-stream-order-proof/verification.md) を参照。
任意 channel/frame 数・任意長 stream・alphabet 外 byte domain・fmt symbolic・
chunk scan/parser integration whole-call は引き続き未証明である。

C6・WAV-PCM-CONV-007 以外の残 Required/NotRun を監査した slice では、AVI-TIME-004 の
stream clock accumulation を対象にした `avi-clock-accumulation` group 2 proof を追加した。
`avi_stream_clock_two_packet_unsampled_exact` は `dwSampleSize == 0` の全 u32 領域で
`avi_stream_clock_step` の 2 packet 逐次適用を独立 oracle と照合し、
`(returned1, returned2, post2)`・step ごとの error precedence・remainder 不変を検査する。
`avi_stream_clock_step_sampled_remainder_domain_exact` は sampled step の成功時
post-remainder が `sample_size` 未満へ正規化され次 packet の事前条件を再成立させることを
全 u32 領域で証明し、任意長 accumulation の帰納仮定を閉じる。sampled の 2 packet 合成は
bitwuzla/cvc5/z3 の 3 solver・複数 oracle 形状で 600 秒 budget を超過することを実測し、
ClockAdvance 経路を保持する full u32 領域では現 proof shape/budget では証明不能として
NotRun に留めた（実測値は
[evidence](../../evidence/al274-avi-clock-accumulation-proof/verification.md) を参照）。
3 packet 以上の任意長 accumulation・sampled 2 packet 合成・`packet_ticks`/`stream_timings`
の Vec commit・stream separation/interleaving・PCM/parser integration は引き続き未証明である。

C6・WAV decode stream-order・AVI-TIME-004 以外の残 Required/NotRun を監査した slice では、
WAV-PCM-CONV-007 の encode 側 stream-order 合成を対象にした `wav-writer-stream-order`
group 5 proof（`wav_writer_stream_order_{s16,s24,s32,float32,float64}_bounded_exact`）を
追加した。scalar encode proof が所有する per-sample 全 `f64` bit pattern に対し、本 group は
固定 stereo 2 frame（4 samples）を 2 回の `write_samples` 呼び出しで
`WavWriter<io::Cursor<Vec<u8>>>` へ流し、`finish` まで完走した出力 byte 列の
header field・data position i の期待 wire byte・`data_len`/`riff_size` backpatch を
独立 oracle と照合する。post-revert 実測は group 合計約 293 秒・max observed RSS
1942716 KiB で、`write_samples` の sample loop を `samples.iter().rev()` へ反転する
mutation を全 5 proof が `assertion failed: &out[start..start + WIDTH] ==
expected.as_slice()` で検出した（scalar helper proof は helper を直接呼ぶため
検出できない合成層の defect）。実測値は
[evidence](../../evidence/al274-wav-writer-stream-order-proof/verification.md) を参照。
任意 channel/frame 数・任意長 sample 列・parameter error・pad byte・
writer/reader round-trip 合成・parser integration whole-call は引き続き未証明である。

続く slice では WAV-ROUNDTRIP-010 / WAV-PCM-CONV-007 の writer→reader
round-trip 合成を対象にした `wav-roundtrip` group 5 proof
（`wav_roundtrip_{pcm_s16,pcm_s24,pcm_s32,float32,float64}_bounded_exact`）を
追加した。直前 slice が所有する encode stream-order と decode stream-order・
scalar helper に対し、本 group は `WavWriter::new/write_samples/finish` の出力を
公開 reader entry `decode_wav` の parser plumbing（`wav_layout` chunk walk・
`parse_fmt`・`WavDataLayout`・body slice・`decode_samples` dispatch・`decoded`
field 写像）へ通し、`DecodedAudio` の metadata と `samples[i]` の f64 bit
pattern を独立 oracle と照合する end-to-end seam を閉じる。s16/s24/s32/f32 は
固定 stereo 2 frame（4 samples、全 `f64` bit pattern）を channels ごとの
`write_samples` 呼び出しで流し、f64 は全 bit 保存で実効 256 symbolic bit が
600 秒 budget を超えるため stereo 1 frame（2 samples、128 bit）へ bound を
下げた（4 samples domain は初回・NaN 分類 oracle 変更後の再試行とも timeout
で、2 samples では約 48–59 秒で Pass）。f32・f64 の NaN 入力は payload bit
同一性を断言せず NaN 分類のみとする（CBMC float mode の solver 限界として
WAV-PCM-CONV-007 float boundary・f32 proof と同じ residual）。post-revert
canonical lane は 5 proof 全件 Pass で、`decode_wav` の body slice を
`data_end - 1` へ狭める production mutation を全 5 proof が
`std::result::unwrap_failed`（`.expect()` panic）で検出した。実測値は
[evidence](../../evidence/al274-wav-roundtrip-proof/verification.md) を参照。
任意 channel/frame 数・任意長 stream・parameter error・pad byte・公開無変換
転送 API・parser integration whole-call・f64 の 2 frame domain は引き続き
未証明である。

続く slice では WAV-PCM-CONV-007 の decode 側 shape 統合を対象にした
`wav-decode-shape-enum` group 13 proof を追加した。当初は symbolic fmt
field を持つ `decode_samples` を対象にしたが、3 構成（2 proof 全 symbolic、
8 per-layout proof、data length concrete pin 後も channels/sample_rate
symbolic のまま）に加え bitwuzla solver・`kani::assume` 整合 guard の
2 variant を試し、いずれも 600 秒 budget 内に完走しなかった。原因は
`is_multiple_of(block_align)` の symbolic 除数であり、整合条件を
`kani::assume` で与えても Ok 経路上の除算自体は残るため cadical・
bitwuzla の双方で timeout した。symbolic fmt field による
`decode_samples` 統合の全域化は現行 budget では infeasible と判断した。

fmt を全て concrete に pin した bounded shape 列挙へ転換した後、
第 1 形態の shape-major 8 proof（1 proof が全 6 supported layout を
直列 decode）は canary で channels×frames=4 の shape が peak RSS
約 8.4 GiB、channels×frames=2 の shape が約 5.5 GiB と 4 GiB 予算を
超過したため採用せず、layout-major の 1 layout×shape 群分割へ再転換
した。最終形は 6 supported layout（u8/s16/s24/s32/f32/f64）× 2 shape
群の 12 proof で、le3 群は channels×frames≤3 の 5 shape
（(1,1)(1,2)(2,1)(1,3)(3,1)）、eq4 群は channels×frames=4 の
(1,4)(4,1) の 2 shape（stereo frames2 は stream-order group が
所有）を対象とし、各 proof が 1 layout の concrete fmt で
`decode_samples` を shape ごとに呼び、per-position `samples[i]` bit・
`sample_format`/`codec`・`samples.len()=channels×frames` を独立
oracle と照合する。
unsupported fmt の decode_samples 統合拒否は、`into_media_error` が
format!-構築する String reason の solver cost が budget を超えることを
2 構成（2 variant 合算・variant 分割後の単独）で実測したため本 slice
では対象外とし、受理判定は `wav_pcm_layout_validation_exact` が全域を
所有する residual とした。fault proof は 3ch frames1 の奇数
block_align=3×width で 1 byte truncate の mid-frame 拒否を全 6 layout
で照合する（同 shape の full data 受理は shape proof が同一 domain
で所有し、oracle を含まない reject 経路のみに絞った）。
data は 32 byte・8 値 alphabet を channels×frames×width（最大
32 byte）で slice し、fmt は tag/bits/channels/sample_rate=48000 を
concrete、block_align/byte_rate を整合導出する。unwind は 24..=32
（shape proof は f32 widen oracle の bit loop、fault は mid-frame reason の
memcmp 25 byte が上限）。この転換は、fmt field を
symbolic にすると `is_multiple_of` の除数が symbolic になり Ok 経路
自体が solver の分岐爆発を起こす一方、shape（channels/frames）を
concrete に列挙し layout を proof 単位で固定すれば各 decode が
stream-order proof と同程度の cost に収まることを示す。fmt 単体の
受理判定は `wav_pcm_layout_validation_exact` が全 bit pattern で
所有済みであり、本 group はその判定を `decode_samples` の data 長
検査・dispatch・error 写像へ接続する層を bounded shape domain で
閉じる。post-revert canonical lane の実測値と mutation 検出は
[evidence](../../evidence/al274-wav-decode-shape-enum-proof/verification.md)
を参照。fmt 全 bit pattern・channels×frames>4 の shape・channels≥5・
frames≥5・任意長 stream・symbolic fmt field・symbolic data length・
全 byte domain・parser whole-call・writer/round-trip は引き続き
未証明であり、WAV-PCM-CONV-007 の overall verdict は NotRun のまま
である。

続く slice では同じ shape enum を MP4 側へ展開し、`mp4-pcm-decode-shape-enum`
group 12 proof を追加した。対象は `decode_pcm_bytes` の
channels×frames≤4 の bounded shape grid で、WAV と同じ layout-major
分割（integer width8/16/24/32 と float width32/64 の 6 width ×
shape 群 {le3: (1,1)(1,2)(2,1)(1,3)(3,1)、eq4: (1,4)(4,1)}、
(2,2) は既存の stereo 2 frame stream-order proof が所有）を採る。
MP4 には WAV の fmt-validation 層がなく `PcmLayout` は proof ごとに
concrete で、symbolic なのは data byte 列（8 値 alphabet）と
signed/big_endian flag のみである。integer は 16 byte storage、
float は WIDTH×4 byte storage を使い、各 proof が shape ごとに
`decode_pcm_bytes` を呼んで `samples.len()=channels×frames` と
`samples[frame×channels+channel]` の per-position bit と
SampleFormat label（float は NaN 分類も）を独立 oracle と照合する。
unwind は proof ごとに 12。post-revert canonical lane は 12 proof
合計約 359 秒・max RSS 約 555 MiB で、`decode_pcm_integer_sample`
の endian dispatch 反転 mutation を width16/24/32 の 6 proof が
FAILED で検出した（width8 は 1 byte sample のため endian が値に
影響せず Pass、float は dispatch 外のため Pass）。実測値と境界は
[evidence](../../evidence/al274-mp4-pcm-decode-shape-enum-proof/verification.md)
を参照。channels×frames>4 の shape・channels≥5・frames≥5・任意長
stream・symbolic layout field・全 byte domain・error 経路 reason
text・C1/C2 任意長 production connection・parser integration
whole-call は引き続き未証明であり、MP4-PCM-EXTRACT-007 の overall
verdict は NotRun のままである。

続く slice では shape enum が明示的に残した error 経路のうち、
`decode_pcm_bytes` の validation→MediaError 写像を対象にした
`mp4-pcm-decode-error` group 6 proof を追加した。各 proof は
concrete な `PcmLayout`（integer width8/16/24/32 は signed/
big_endian を symbolic、float width32/64 は signed=true 固定で
big_endian symbolic）で、channels{0,1,2,3} × frame 幅由来の
data_len 候補（0・W-1・W・W+1・CW-1・CW・CW+W・2CW の重複除去、
最大 48 byte）を concrete zero byte 列として sweep し、production
`decode_pcm_bytes` を直接呼ぶ。分類の期待値は既存の独立 oracle
`expected_decode_pcm_validation` を再利用し、Accept は
`samples.len()==data_len/width` と `SampleFormat` label、
MidSample/MidFrame は `MediaError::Malformed` variant と static
reason text の exact 一致を照合する。unwind は proof ごとに 48 で、
30 byte の reason literal memcmp が支配的である（shape-enum の
12 より深いが、4 GiB budget・600 秒 timeout 内に収まる）。
post-revert canonical lane は 6 proof 合計 507.339 秒・max RSS
1,481,024 KiB で、MidSample/MidFrame の static reason literal を
相互に swap する mutation を 6/6 proof が reason text assertion
failure で検出した。byte-for-byte revert は sha256 で確認済み。
実測値と境界は
[evidence](../../evidence/al274-mp4-pcm-decode-error/verification.md)
を参照。channels≥4・3 frame 以上の (channels,data_len) 組合せ・
任意長 stream・全 byte domain・symbolic layout field・accept 経路の
per-sample wire value（channels×frames>4 shape）・UnsupportedWidth
経路の `format!` reason text（solver budget リスクで未証明）・
C1/C2 任意長 production connection・parser integration whole-call
は引き続き未証明であり、MP4-PCM-EXTRACT-007 の overall verdict は
NotRun のままである。

続く slice では同じ `mp4-pcm-decode-error` group 6 proof の
bounded `(channels, data_len)` sweep を data_len 軸で拡張し、
`decode_pcm_bytes` の validation→`MediaError`/`SampleFormat`
写像を 4 frame 相当（data_len≤96 byte、accept 最大 4 frame）まで
閉じた。channels は {0,1,2,3} のまま据え置いた。当初設計した
channels{0..7}×frames≤4 の全面拡張は canary の width8 proof が
600 秒で timeout し budget 超過を実測したため縮小し、channels≥4
は residual に残した。proof 数・harness 名・group 名・oracle・
unwind(48) は slice21 と同一で、canonical harness 数 228 は
変わらない。post-revert canonical lane は 6 proof 合計 1686665 ms
（約 28.1 分）・max RSS 4037336 KiB（`integer_error_width32`、
4 GiB budget の約 96%）で、MidSample/MidFrame の static reason
literal を相互に swap する mutation を 6/6 proof が reason text
assertion failure で検出した。byte-for-byte revert は sha256 で
確認済み。実測値と境界は
[evidence](../../evidence/al274-mp4-pcm-decode-error-wide/verification.md)
を参照。channels≥4・5 frame 以上の (channels,data_len) 組合せ・
任意長 stream・全 byte domain・symbolic layout field・accept 経路の
per-sample wire value（channels×frames>4 shape）・UnsupportedWidth
経路の `format!` reason text（solver budget リスクで未証明）・
C1/C2 任意長 production connection・parser integration whole-call
は引き続き未証明であり、MP4-PCM-EXTRACT-007 の overall verdict は
NotRun のままである。

続く slice では `mp4-pcm-decode-shape-enum` が residual として
残した shape 列挙のうち bounded/enumerated で成立する
channels×frames∈{5,6} 領域を対象にし、新 group
`mp4-pcm-decode-shape-enum-wide` 6 proof を追加した。対象は
`decode_pcm_bytes` の wide shape 群 6 shape
{(1,5)(5,1)(1,6)(6,1)(2,3)(3,2)} で、既存の
channels×frames≤4 の 8 shape（product≤4）と合併すると
channels≤6・frames≤6・channels×frames≤6 を満たす全 14 組が
完結する。oracle・unwind(12)・layout-major 構造は slice20 と同一で、
integer は 24 byte・float は WIDTH×6 sample の symbolic storage を
使う（既存 proof の storage・domain は変更しない）。post-revert
canonical lane は 6 proof 合計 605869 ms・max RSS 1609856 KiB
（`integer_shape_wide_width32`、4 GiB budget の約 38%）で、
`decode_pcm_integer_sample` の endian dispatch 反転 mutation を
integer width16/24/32 の 3 proof が FAILED で検出した（width8 は
1 byte sample のため endian が値に影響せず Pass、float は
dispatch 外のため Pass）。byte-for-byte revert は sha256 で
確認済み。canonical harness 数は 228→234、canonical local は
209→215 に増えた。実測値と境界は
[evidence](../../evidence/al274-mp4-pcm-decode-shape-enum-wide/verification.md)
を参照。channels×frames>6 の shape（channels≥7・frames≥7・
product>6 内部形状を含む）・error/accept 境界の channels≥4・5
frame 以上（slice22 canary で infeasible 実測済み）・任意長
stream・全 byte domain・symbolic layout field・error 経路 reason
text・C1/C2 任意長 production connection・parser integration
whole-call は引き続き未証明であり、MP4-PCM-EXTRACT-007 の overall
verdict は NotRun のままである。

続く slice では `wav-decode-shape-enum` が residual として残した
WAV 側の同型領域を対象にし、新 group `wav-decode-shape-enum-wide`
6 proof を追加した。対象は production `decode_samples` の wide
shape 群 6 shape {(1,5)(5,1)(1,6)(6,1)(2,3)(3,2)}
（channels×frames∈{5,6}）で、MP4 wide と同一の shape 集合を WAV
seam へ適用する。oracle・layout-major 構造・8 値 alphabet・
concrete fmt（sample_rate=48000、block_align=channels×width・
byte_rate 整合導出、block_align≤48・byte_rate≤2,304,000）は
slice19 と同一で、unwind は 24 を維持する（支配的 loop は f32
widen oracle の 22 反復 bit loop）。storage は既存 32 byte が
product≤4 の最大需要 f64×4=32 byte 向けのため、wide 専用に
layout 0..=4（width≤4、最大需要 24 byte）用の 24 byte storage と
layout 5（width8、最大需要 48 byte）用の 48 byte storage を
明示要素展開で追加した（初期化 loop を持たず unwind 予算を
消費しない。既存 proof の storage・domain・unwind は無変更）。
helper は `assert_decode_samples_layout_shapes` の本体を storage
引数を取る variant へ移し、既存 wrapper は 32 byte storage を
渡す薄い委譲として残したため、既存 13 proof の harness 本体は
無変更である。

heaviest 3 proof（width32・float32・float64）の subset canary が
全件 budget 内で Pass した後、full group canary・mutation・
post-revert を実行した。post-revert canonical lane は 6 proof
合計 738389 ms・max RSS 1474504 KiB（`width32`、4 GiB budget の
約 35%）で、`decode_samples` の s16 dispatch byte order 反転
mutation を `wav_decode_samples_shape_wide_width16_bounded_exact`
が `assertion failed: samples[i].to_bits() == bits` で FAILED
検出した（width8/24/32・float32/64 は当該 dispatch arm を
通らないため Pass）。byte-for-byte revert は sha256 で確認済み。
canonical harness 数は 234→240、canonical local は 215→221 に
増えた。実測値と境界は
[evidence](../../evidence/al274-wav-decode-shape-enum-wide/verification.md)
を参照。channels×frames>6 の shape（channels≥7・frames≥7・
product>6 内部形状 (2,4)(3,3)(4,2) 等を含む）・fmt 全 bit
pattern・unsupported fmt の decode_samples 統合拒否・symbolic
fmt field・symbolic data length・任意長 stream・全 byte domain・
wide shape の mid-frame 拒否個別網羅・parser whole-call・
writer/round-trip は引き続き未証明であり、WAV-PCM-CONV-007 の
overall verdict は NotRun のままである。

さらに次の slice では wide が residual として残した
channels×frames>6 領域のうち bounded/enumerated で成立する
product 7..=8 band を対象にし、新 group
`wav-decode-shape-enum-wider` 6 proof を追加した。対象は
production `decode_samples` の wider shape 群 6 shape
{(1,7)(7,1)(1,8)(8,1)(2,4)(4,2)}（channels×frames∈{7,8}、最大
8 sample/decode、6 shape 合計 46 sample/decode）で、oracle・
layout-major 構造・8 値 alphabet・concrete fmt
（sample_rate=48000、block_align=channels×width・byte_rate
整合導出、block_align≤64・byte_rate≤3,072,000）は先行 slice
と同一、unwind は 24 を維持する（支配的 loop は f32 widen
oracle の bit loop で、shape 反復 6・sample 反復 ≤8 はより
浅い）。storage は wide 専用 24/48 byte では product 8 の最大
需要（width≤4 は 8×4=32 byte、width8 は 8×8=64 byte）を
収められないため、wider 専用に layout 0..=4 用の 32 byte
storage と layout 5 用の 64 byte storage を明示要素展開で
追加した（既存 proof の storage・domain・unwind は無変更）。

heaviest 3 proof（width24・width32・float64）の subset canary
が全件 budget 内で Pass した後、full group canary・mutation・
post-revert を実行した。post-revert canonical lane は 6 proof
合計 821644 ms・max RSS 1892828 KiB（`width32`、4 GiB budget
の約 45%）で、同じ s16 dispatch byte order 反転 mutation を
`wav_decode_samples_shape_wider_width16_bounded_exact` が
FAILED 検出し、byte-for-byte revert は sha256 で確認済み。
canonical harness 数は 240→246、canonical local は 221→227 に
増えた。実測値と境界は
[evidence](../../evidence/al274-wav-decode-shape-enum-wider/verification.md)
を参照。channels×frames≤8 の bounded grid は product≤4 の
8 組（7 shape は wav-decode-shape-enum、(2,2) は
wav-pcm-stream-order）・product 5..=6 の 6 shape
（wav-decode-shape-enum-wide）・product 7..=8 の 6 shape
（wav-decode-shape-enum-wider）の合併で全 20 (channels,frames)
組を網羅する。channels×frames>8 の shape（channels≥9・
frames≥9・product>8 内部形状 (3,3)(2,5)(5,2)(3,4)(4,3) 等を
含む）・fmt 全 bit pattern・unsupported fmt の
decode_samples 統合拒否・symbolic fmt field・symbolic data
length・任意長 stream・全 byte domain・wider shape の
mid-frame 拒否個別網羅・parser whole-call・writer/round-trip
は引き続き未証明であり、WAV-PCM-CONV-007 の overall verdict
は NotRun のままである。

さらに次の slice では `decode_samples` の bounded symbolic
data length を対象にし、新 group `wav-decode-bounded-length`
を追加した。固定仕様は mono concrete fmt × symbolic bounded
sample count 0..=12 の Ok-path 6 proof（6 supported layout）
と channels{1,2,3}×6 layout の非整列長 mid-frame reject-path
1 proof の計 7 proof だったが、analysis §4.3 の shrink ladder
に従い canary で実測縮小した。width24 Ok-path は K=12・K=10・
K=9 のいずれも 600 秒 timeout に達し cbmc peak RSS は約
22〜29 GB（4 GiB budget の約 5〜7 倍）を記録した。K=9 で
per-width storage（width24 は 27 byte に縮小）へ変えても
4 分時点で RSS 約 26 GB に達したため打ち切り、width8 の
K=9 canary も 556886 ms で未完了 exit だった。symbolic count が
Vec capacity・chunks_exact・oracle の trip count を全て
symbolic にするため、storage 縮小では solver 負荷が下がら
ないことが実測で確認できた。一方 reject-path は frame
alignment guard の手前で early return するため decode loop
を踏まず、`wav_decode_samples_len_reject_bounded_exact`
1 proof は約 51 秒・peak RSS 約 941 MB で Pass した。

この結果、group は reject-path のみの 1 proof に縮小した
（mono Ok-path は measured-infeasible として除外）。
mutation は frame alignment guard の除数を `frame_bytes`
から `1` へ変異させる semantic mutation で、reject proof が
VERIFICATION:- FAILED（`expect_err` が `Ok` を受け取り
panic）を検出し、byte-for-byte revert 後に再 Pass した。
canonical harness 数は 246→247、canonical local は 227→228
に増えた。実測値と canary ladder の判断記録は
[evidence](../../evidence/al274-wav-decode-bounded-length/verification.md)
を参照。channels{1,2,3}×6 layout の非整列長 reject は
Pass だが、symbolic data length の受理側 decode（mono
sample 数 0..=12 の Ok-path）・channels≥2 の arbitrary
length Ok-path・整列長側の symbolic bounded length は
引き続き未証明であり、WAV-PCM-CONV-007 の overall verdict
は NotRun のままである。

## WAV PCM conversion/round-trip assurance boundary closeout

round-3 boundary analysis は、WAV-PCM-CONV-007 / WAV-ROUNDTRIP-010 の次 slice を新規 proof ではなく assurance boundary closeout と定めた。shape enum ≤8 の 19 shape（(2,2) は fixed stereo stream-order proof が所有）、concrete representative mid-frame reject、writer scalar/stream-order、fixed stereo round-trip までが proven bounded local evidence であり、この分類は runtime assurance を増やさない。

product 9..=10 shape band は linear estimate で budget 内に見えるが、production decode loop に channel/frame shape 固有の分岐がなく、次の band で 4 GiB 付近へ達する。したがって fallback として cost 見積だけを残し、実装は推奨しない。mono Ok-path symbolic bounded count、symbolic bounded data length、symbolic fmt field、unsupported fmt integration、f64 stereo 2 frame round-trip は measured-infeasible と分類する。concrete invalid-layout variant matrix（ZeroLayout/BlockAlignMismatch/ByteRateMismatch）の sample_layout/decode_samples 統合 propagation、任意長、dynamic Vec、parser whole-call、diagnostics、I/O、allocation、公開 API 全体 no-panic、stream 層の full byte domain、writer error/pad/backend 経路、reader 側任意 byte 列は Deferred である。precision conversion の NaN sign/payload/quiet bit 変化は Accepted residual、transparent same-format transfer API と PcmU8/PcmS8 writer variant の不在は product/contract gap と分ける。両 Property の overall は Required/NotRun のままである。[closeout evidence](../../evidence/al274-wav-pcm-conv-assurance-boundary-closeout/closeout.md)

C1/C2/C5 prefix-transition proof では、harness 内の input generation loop 自体が unwinding assertion を
失敗させた。固定長 input は loop で埋めるより明示的な配列要素へ展開した方が、unwind budget と solver costを
小さくできる。非空 prefix を保持する step proof と full scalar overflow complement を分けると、
end-to-end composition を u8/full-width cross product へ広げなくても接続の責務を分離できた。
width16 integer と width32 float の 1 sample step は約 118 秒/3.01 GiB・約 85 秒/2.91 GiB と、
4 GiB 未満だが stream-copy cliff に近い費用だった。proof 完了値であって任意長 proof の cost ではない。
[実測と境界](../../evidence/al274-mp4-pcm-connection-proof/verification.md)。

C1 spc=2 outer-loop seam では、whole loop や任意長 prefix を直接広げず、already-expanded `per_chunk` 長4・position 0..3 の finite case split に分けると、spc=2 の intra-chunk cursor arithmetic と same-index pairing を production seam で実用予算内に検査できた。post-revert canonical lane は 4 proof 合計 44.190 秒・max RSS 395676 KiB で、checked add 後に cursor を chunk base へ戻す mutation を 4/4 harness の assertion failureで検出した。この形が有効なのは fixed len/constant position の 1 iteration seam であり、arbitrary prefix composition、whole-loop composition、Vec frame/allocation、arbitrary spc/spc>=3、missing/trailing synthesis、stsc expansion、parser whole-call、Property overall へ転用しない。

関連する finite-shape regression では、`mp4_chunk_map_end_to_end_len3_multi_chunk_fixed_shape_exact` の state space が historical raw logs の 127977 steps / 5535 VCC から builder refactor 後の 163936 steps / 6727 VCC へ増え、一時 verdict 未到達の NotRun になった。proof-cost decomposition で enum state representation を除去し outer-loop seam を保持した結果、post-change は 128707 steps / 5989 VCC へ戻り、current fresh lane は 47.657 秒・3514068 KiB の standalone target measurement と 6/6 Pass の canonical group で Pass した。historical pre-refactor Pass/cost は current assurance の根拠ではなく、timeout/incomplete solver record を coverage に数えない。

## コスト比較の現状と未解決事項

[集計設計](../../evidence/al274-kani-coverage-matrix/cost-matrix-design.md)では、
proof 間で共有する計測を Property/assurance pack で二重計上しない。
timeout の経過時間、途中の RSS、欠測の peak RSS は完了時の計測に置き換えない。

旧 proof の多くは 600〜1500 秒級の timeout で verdict を返さなかった。新しい local proof は数秒〜数十秒で Pass している。2026-11-30 の `evidence/al274-kani-coverage-matrix/cost-comparison.md` は、local proof group 別の elapsed/max RSS/選択再実行 cost を集約した。ただし、これは旧新 proof の等価比較ではない。

- 旧 timeout の wall clock は proof 完了コストではなく timeout 到達である。
- canonical 1500 秒/proof と ablation 600 秒 cap は条件が異なる。
- runner 環境、Kani/CBMC version、入力領域、proof の対象が異なる。
- 一部旧 proof の peak memory は欠測または進行中観測値であり、systematic な同条件比較ではない。
- canonical entrypoint、direct runner、post-revert warm-cache は実行条件が異なり、速度比・メモリ削減率を計算しない。

したがって、現時点で確実に言えるのは「新しい local proof は実用予算内で verdict を返す」「旧 whole-call proof は Required assurance として機能しなかった」「group 単位の選択再実行 cost は matrix に記録できる」までである。`mp4_extract_sample_bytes_first_error_bounded_exact` は 3 entry/10 byte/最大 6 byte output で max RSS 3526920 KiB に達し、4 entry 以上・任意長 Vec・multi-chunk・parser integration への直接拡張を阻む cost cliff を示した。完全な同条件比較は測定条件を揃える後続作業であり、欠測や timeout を推定で埋めない。

## 今後に残る論点

- PR #281 で観測された valid proof timeout のような非線形 bitvector 算術に対し、Property 分解・lemma・solver のどれで解くか。
- MP4 sample table の残り（stts/ctts、より大きな table、parser integration）、MP4 PCM extraction の scalar/stream-copy/decode-validation-ordering subboundary 外、AVI timing accumulation、AVI PCM decode の Required proof 実装。WAV PCM writer/reader の残りは bounded local proof の追加ではなく、transparent transfer API、PcmU8/PcmS8 writer variant、任意長 production correspondence の設計判断である。
- 任意長 scan/iteration、nested walker、dynamic Vec/copy を small model からどう拡張するか。WAV-PCM-LAYOUT-006 の scalar validation、WAV-PCM-CONV-007 の integer/float decode・writer encode scalar proof、両側 stream-order proof、shape enum ≤8 の 19 shape（(2,2) は fixed stereo stream-order proof が所有）、concrete representative bounded-length reject は実施済み。mono Ok-path symbolic count、symbolic bounded length、symbolic fmt、unsupported fmt integration、f64 stereo 2 frame round-trip は measured-infeasible であり、次候補は shape enumeration の延長ではなく任意長 production correspondence の設計である。
- Lean 等の強い手法の導入可否。対象は任意長・任意回数の算術不変条件に限定して評価する。
- legacy whole-call proof を registry から物理削除する時期。代替 assurance と requirement state の整理が先である。
- 旧 `docs/specs/formal-verification.md` との最終統合 → Issue #278 で解決済み。同書は Verification Specification として再構成され、per-Property の詳細は coverage matrix と boundary spec が担う。

## 実務上のチェックリスト

新しい proof を追加するときは、次を先に書く。

1. Property と製品契約。
2. production helper と独立 oracle。
3. 入力領域、assume、unwind bound、stub。
4. 証明できない範囲と proptest への接続。
5. 実行予算と支配要因の仮説。
6. mutation で検出できるべき反例。
7. spike と canonical の区別。

この順序を逆にして harness 実装から始めると、証明対象が API 全体へ膨らみ、timeout と保証範囲の曖昧さが再発する。
