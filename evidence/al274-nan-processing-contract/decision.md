# PCM の処理境界と検証判定

対象は `audio-lens#274`。仕様の正本は [PCM の処理境界と NaN 契約](../../docs/specs/formal-verification-boundary.md#pcm-の処理境界と-nan-契約) に置く。[一次資料調査](../al274-nan-convention-research/README.md) では、FFmpeg の同一幅転送で PCM サンプル語を保存し、幅変換と乗算で signaling NaN を quiet 化し得ることを確認した。

## 反例の再判定

既存の Windows native witness は、Float32 mono 48 kHz の 1 sample を本番 reader と range reader で f64 に広げ、Float32 writer で出力した。`0x7f800001 → 0x7ff8000020000000 → 0x7fc00001` では各出力が NaN なので、精度変換契約では許容する。NaN の符号・payload・quiet bit の完全保存は、各形式の浮動小数点精度変換に限り Accepted residual とする。同じサンプル語の変化が無変換転送で発生すれば、Required の全ビット保存に対する不具合と判定する。[native 反例](../al274-wav-nan-bits-proof/verification.md)

旧 bit 同一性 assertion が Fail した履歴を保持する。CBMC では signaling と quiet の入力が同じ固定 NaN に写り、signaling 入力の値と偶然一致する出力が得られた。この成功は native のビット保証に使えない。後続の無変換転送では浮動小数点演算から独立した整数サンプル語 oracle を使う。[Kani 診断](../al274-native-kani-float-semantics/verification.md)

## 要求状態と verdict

| 対象 | 判定と根拠 |
| --- | --- |
| WAV-PCM-CONV-007、WAV-ROUNDTRIP-010 | 旧 Required/Fail から現行 Required/NotRun。旧 assertion が要求したビット同一性は無変換転送で引き続き Required。観測済みの f32↔f64 経路には各段階の NaN 分類を適用する。新契約での公開数値経路の統合検証と、公開経路での無変換転送の接続検証が未実施。f64 wire scalar、f32 精度変換 scalar、非 NaN proptest の既存 Pass は各宣言範囲に限る。 |
| MP4-PCM-EXTRACT-007 | 同じ Accepted residual を C4 の f32→f64 精度変換に適用する。C2 の選択と連結は無変換転送で全ビット保存を要求する。C4 f64 scalar のワイヤ同一性と C4/C5 の有限形状の結果は既存範囲に限る。C1/C2/C5 の任意長定理と production 対応は Required/NotRun のため overall は NotRun。 |
| AVI-PCM-005 | first-audio の `wb` 連結は無変換転送。WAVEFORMATEX から f32→f64 への decode は精度変換。既存の mono 1 sample の float proof は +0、−0、+1.5、−2.5 のみ。NaN 分類、複数 channel/frame、任意 format/error combination の接続は Required/NotRun。overall は NotRun。 |
| DSP・解析・再生 | 各処理は NaN/±∞ の受理条件と事後条件を明記し、後段へ渡す値、状態、観測できる結果を検証する。転送の bit 同一性や精度変換の NaN 分類とは独立した製品要件として Required/NotRun。処理別の未決事項は後述する。 |

既存の whole-call symbolic proof の Deferred、WAV の dynamic arbitrary length proof の Deferred、AVI の任意長 copy・dynamic Vec・walker/parser 合成の Deferred を維持する。MP4 の C1/C2/C5 は上表の Required を適用する。今回の判定は既存 proof の入力領域、assertion、assurance kind、実行結果を変えない。[処理境界別 matrix](../al274-kani-coverage-matrix/coverage-matrix.md)

## 次の lease 候補

下記は着手候補。実装の成果と受入証拠は各 lease で対応する製品経路と SHA に結び付ける。

| Lease | 設計と完了条件 | 検証入口 |
| --- | --- | --- |
| 公開経路と転送境界の設計 | 呼出側が選ぶ操作を同一形式の無変換転送と数値変換に分け、PCM 表現（符号化種別・幅・エンディアン）、frame/channel の順序、範囲と出力形式から事前条件を判定する。無変換経路では元のサンプル語を数値変換前に渡せるようにする。reader から f64 writer への接続だけを持つ場合は、無変換の要求を明示的に拒否するか別経路を提供する。MP4 の C2 と AVI の `wb` は同じ規則を使い、選択順と失敗優先順位も検証する。 | `mise run test al-media`、`mise run test-formal`。既存の bounded 比較は `mp4-pcm-stream-copy`、`avi-wb-concatenation` を選択実行。負例は quiet bit だけの反転、payload と符号の変更、frame/channel の取り違えを整数 oracle で検出する。 |
| 共通分類と公開接続の検証 | WAV reader/range reader と writer、MP4 の C4/C5、AVI の WAVEFORMATEX の実経路を独立 oracle に接続する。正負の sNaN/qNaN と複数 payload は、精度変換の各出力の指数部が全 1、仮数部が非ゼロであることを確認する。非 NaN は ±0、subnormal、有限境界値、±∞ と既存の丸め規則を照合する。NaN→有限値または∞の変更を検出し、quiet 化は許容する。AVI に NaN と複数 channel/frame の接続証拠を追加する。 | `mise run test-formal`、`mise run test al-media`。局所の比較は `wav-pcm-float-conversion`、`wav-writer-float-encode`、`mp4-pcm-float-conversion`、`mp4-pcm-decode`、`avi-pcm-integration`。native witness を Windows/macOS/Linux の Required OS-L1 で検証し、対応環境の Kani 証拠は宣言領域に限る。 |
| DSP・解析・再生の非有限値契約 | DSP の演算・状態更新に NaN/±∞ が到達した場合の伝播範囲と次フレームへの影響、解析の欠測と有効サンプル数・Validity・Provenance の対応、再生の拒否・置換・ミュートの選択と通知を製品の処理ごとに決める。入力から出力と状態への遷移、混在フレームと全サンプル非有限のケースを独立 oracle で判定する。再生の本番 OS API は提供範囲に応じて Windows EXT-L3 の仮想 endpoint で検証する。 | `mise run test al-analysis`、`mise run test al-service`、再生経路を変更する場合は `mise run test al-gui`。本番再生の対象経路と正規実行入口は再生契約の lease で確定する。 |

既存 Kani group の再実行は PowerShell で例として次のように選択する。対応する native/WSL2 環境で実行し、runner の verdict と raw log を確認する。

```powershell
$env:AL_KANI_HARNESS_GROUP = 'wav-pcm-float-conversion'
mise run test-formal-kani
Remove-Item Env:AL_KANI_HARNESS_GROUP
```

MP4 の任意長定理は既存の別 lease に残す。共有する PCM 表現、転送・分類 oracle、変換 witness、非有限値処理の hook は Ruviform へ還元する。AudioLens はコンテナ選択・順序・エラー優先順位と、解析・再生の製品方針および独立した受入を担当する。[Ruviform Issue 起票文案](ruviform-issue-draft.md)
