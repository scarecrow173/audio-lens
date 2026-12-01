# MP4 PCM 抽出の検証境界

## 完了判定

MP4-PCM-EXTRACT-007 は、選択した PCM sample description に対応する bytes を範囲外参照や順序の変化なく取り出し、宣言された形式に従って native-scale の interleaved `f64` にする Property である。要求状態は `Required`、全体 verdict は `NotRun` のままとする。局所 `Bounded Exhaustive Pass` の合計や、正規レーンの `Property Tested Pass` は全体の証拠にならない。

完了には、下表 C1–C6 の各条件について、(1) 実際の caller が前段の事後条件から後段の事前条件を満たす証拠、(2) 後段の事後条件が上位 Property のどの部分を満たすかの対応、(3) 指定した強度の実走 verdict が必要である。形式的な接続が必要な条件では、同じ production 処理を証明するか、モデルの仮定・帰納ステップと production の対応を別途示す。モデルと実装の出力が有限ケースで一致しても、任意長実装の定理にはならない。未達の Required 条件が一つでもあれば全体は `NotRun`（反例が確認された場合は `Fail`）とし、保証の弱化は別途承認を要する。

## 接続条件

| ID・接続 | 既存証拠と不足 | 必要保証・リスク | 後続の検証境界 |
| --- | --- | --- | --- |
| C1 sample table → chunk map | [table/chunk-map](../al274-mp4-table-chunk-map-proof/boundary-analysis.md)：`stsc` と chunk 単位の局所合成。entry 数 0–2 の証明などを複数 chunk の全体へ外挿できない。 | `stsc`、`stsz`、`stco`/`co64` から生成する各 entry の offset・size・description index が表と一致し、sample 順に並ぶこと。count 不一致や overflow を検出した場合は map を返さないこと。 | 固定幅 checked 算術・一遷移は Kani の網羅対象。chunk ごとの index/count/offset と prefix の不変条件を明示し、有限モデルなら実際の上限を記録する。複数 chunk・description の切替を独立 oracle の生成テストと parser fixture で照合する。MP4-TABLE-005 自体の closure は別 slice。 |
| C2 chunk map → sample extraction/copy | [range](../al274-mp4-pcm-extraction-proof/boundary-analysis.md) は `u64` offset・`u32` size・`usize` length 全域。[copy](../al274-mp4-pcm-stream-copy-proof/boundary-analysis.md) は 3 entries・10 source bytes、代表 offset/size/index/alphabet に限定。 | 選択された entry の範囲だけを map 順に連結し、選択外は不正でも読み取らず、最初の選択内不正を既存優先順で拒否すること。別 track の音、重複・欠落、範囲外参照が生じうる。 | range 全域 proof を維持し、任意の既処理 prefix に対する filter・checked range・append または最初の失敗の一遷移を形式境界とする。4+ entries・複数 chunk・大容量は oracle と生成/統合テストでも検査するが、3-entry モデルで一般の prefix を証明したとはしない。重複/空 range を暗黙に除外しない。 |
| C3 copied bytes → decode validation | [validation](../al274-mp4-pcm-decode-proof/boundary-analysis.md)：`float`/`bits`/`channels` は全域、length は構造を代表する 8 形状。 | 選択 entry の layout と実際に連結した byte 長で、unsupported width → mid-sample → mid-frame の優先順を適用すること。受理時は正の width を返し、非零 channel の caller では完全な frame に分割できること。 | Kani では `(float, bits, channels, len: usize)` の算術・受理と拒否の補集合を対象にする。private helper の zero-channel 動作と、公開 caller の zero-channel/rate 拒否を区別する。個別 entry の長さが frame 整列するとは仮定しない。 |
| C4 validation → integer/float scalar | [integer](../al274-mp4-pcm-extraction-proof/boundary-analysis.md) の 8/16/24/32-bit × signed/endian、[float](../al274-mp4-pcm-float-conversion-proof/boundary-analysis.md) の 32/64-bit × endian は、いずれも固定幅の全 wire bits。 | 受理幅で区切った bytes を正しい helper に渡し、符号、unsigned offset、endian、型ラベルを保つこと。誤った dispatch は全サンプルの値を変える。 | Kani の既存 scalar proof を再利用し、validation の返す幅が `chunks_exact` と配列変換の長さを満たし、宣言と同じ endian/sign/width が渡ることを接続で確認する。型ラベルと float dispatch は統合でも検査する。 |
| C5 scalar → frame alignment/interleaving | [integer ordering](../al274-mp4-pcm-decode-proof/boundary-analysis.md) は 2 channels × 2 frames、代表 byte alphabet、最大 16 bytes。float stream・mono/3+ channels・1/3+ frames は範囲外。 | `n = len / width`、`i = frame * channels + channel` のとき、出力 `i` は連結 byte 列の `i * width` から始まる scalar 一つに対応すること。順序・要素数がずれると時間軸やチャンネルが入れ替わる。 | index/stride と loop の prefix 遷移を形式境界とし、有限モデルを使う場合は channels/frames/alphabet の上限を明示する。生成テストでは識別可能な channel/frame 値、float 両幅、空・不整列・大容量を含める。Vec 容量や OOM はこの不変条件の主張に含めない。 |
| C6 declaration / parser → first PCM selection | [declaration](../al274-mp4-pcm-declaration-proof/README.md) は局所 layout/capability。first PCM entry の規則を track 全体の結果とはみなさない。 | 抽出有効時の `soun` だけを対象に最初の認識可能な PCM entry を選び、その 1-based description index と同じ layout を C1–C5 に渡すこと。欠損 table・非対応・復号拒否で後続 track を試す経路、最初の `Ok`（空の受理を含む）で選択を固定する経路、構造エラーを伝播する経路を区別すること。 | 実 parser の統合 fixture で、複数 track/description、非 PCM、非対応幅・不整列、空・欠損 table、構造破損後に正常 track がある場合、選択後の secondary track を検査する。独立 oracle で選択 index、PCM と metadata、observation/error の分類を比較する。異常 box/table/count の探索には Fuzzing を使うが、未発見を no-panic proof としない。 |

上表の bounded model は有限の組合せを検査するための境界であり、runner の timeout や unwind、分割手法の採否ではない。後続ではモデルの宣言領域、到達可能な成功・拒否経路、独立 oracle、unwinding assertion を記録する。既存 slice は記録された有限再パラメータ化を使い、`kani::assume` や fmt/alloc/I/O stub で領域を狭めていない。新たな assume/stub は事前条件の出所・充足性・実装との等価性を示せる場合に限り、採用前に監査する。

既存 local proof の予算は 1 proof 600 秒以内・peak RSS 4 GiB 未満を維持する。後続の接続 proof はこの予算を起点に計測するが、Property/pack の完全予算は未計測である。予算超過時は完了扱いも領域の無断縮小も行わず、実測と不足する保証を記録する。

Lean は C1/C2/C5 の任意長 prefix・連結・index の定理が必要なときの候補で、整数モデルから Rust の固定幅・checked 演算への対応が別途必要である。TLA+ は C6 の track 選択と拒否・継続の遷移規則が複雑になった場合の設計モデル候補であり、byte fidelity や parser の Rust 実装を証明しない。いずれもこの slice では採否を決めず、実走しない。

直接の whole-call 形式検証は、任意長の Vec の確保そのもの、I/O、OOM、診断文言、圧縮 codec の復号意味論、公開 API 全体の no-panic に適用しない。PCM の論理的な長さ・順序の接続条件は残す。診断や I/O は必要な振る舞いを通常テストで、公開入口の異常入力は該当 corruption Property の proptest/Fuzzing で扱う。AVI residual、MP4-TABLE-005、WAV-WRITER-009、4+ entries・任意長 Vec・multi-chunk・parser integration の直接 proof 実装は対象外。runner/Daily、bounded/lazy/分割の実行戦術は、保証境界を確定した後に評価する。

## f32 NaN の契約判定

`decoded.f64le` の[内部 PCM 表現](../../docs/knowledge/architecture-overview.md)は native-scale の interleaved binary64 であり、入力 binary32 をそのまま保存する形式ではない。`decode_pcm_f32_sample` は endian を解決した後に `f64::from(f32)` を行う。[Rust の NaN 規則](https://doc.rust-lang.org/std/primitive.f32.html#nan-bit-patterns)は算術変換後の NaN の符号・ペイロード・quiet bit を固定しない。製品契約に binary32 NaN のビット往復要件はなく、native-scale は非 NaN の値と精度を保つ要件である。

したがって widening 後の **f32 NaN sign/payload/quiet bit の exactness は Accepted residual** とする。f32 入力を NaN として保つこと、非 NaN（符号付きゼロ・subnormal・無限大を含む）の widened bit 同一性、f64 入力から f64 へのワイヤビット同一性は従来どおり維持する。特定の f32 NaN の出力ビットを固定した比較や、artifact から元の f32 NaN を復元する用途は保証しない。将来必要になれば、対象ビット写像、対象プラットフォームと下流互換性を明示して製品契約の承認を得る。ここでは API、実装、Required の分類、既存 proof verdict を変更しない。
