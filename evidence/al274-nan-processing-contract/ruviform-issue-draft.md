# Ruviform Issue 起票文案

タイトル候補は「[design/test] PCM サンプル語の無変換転送・精度変換契約と検証支援」。

公開前に Coordinator が既存契約と Issue を照合する。`NaN PCM` の Issue 検索では同じ受入範囲を掲げた Issue を確認できなかった。既存の `ruviform#1015` は形式的検証全体の関連 Issue である。対象が重複する場合は既存 Issue に追記する。

### 種別

設計・ADR、テスト・検証。

### 概要

PCM サンプル語の全ビット保存と、数値精度変換での NaN 分類を共通契約として定義する。AudioLens と Synvelis がそれぞれの接続で使える独立 oracle と検証用入力を整備する。非有限値を処理する製品が境界ごとの方針を渡せる接点を設計する。

### 詳細

- 無変換転送では、生 PCM を整数サンプル語として比較する oracle を用意する。同一エンディアンの場合は PCM byte 列も一致させ、エンディアンの並べ替えでは各サンプル語のビットと順序を保つ。対象は正負の sNaN/qNaN と複数 payload、±0、subnormal、±∞、有限値を含む。
- 浮動小数点の精度変換では、出力の指数部と仮数部を検査する独立 oracle で NaN → NaN を判定する。quiet 化、符号と payload の変化を許容する。非 NaN の丸め、overflow、符号付きゼロの精度は別に照合する。float → 整数では選択した非有限値処理の規則を検証する。
- precision conversion witness は入力と中間・出力の幅、ビット、分類、native OS/Arch、実行対象 SHA を記録する。`0x7f800001 → 0x7ff8000020000000 → 0x7fc00001` を既存観測例とする。同じ quiet bit の変化を転送 oracle が失敗と判定することを確認する。
- DSP の非有限値処理は、呼出側が伝播・拒否・置換等の方針を選び、適用結果を観測できる接点を設計する。AudioLens の欠測・Validity・Provenance、Synvelis の RT とデバイス出力など、製品固有の方針は各 consumer が所有する。

### 受入条件

- [ ] Windows/macOS/Linux の OS-L1 で、採用した PCM 幅と両エンディアンの無変換転送を独立 oracle が照合し、quiet bit 反転、符号反転、payload 改変、サンプル順序の改変を検出する。
- [ ] f32↔f64 の各方向で両種の NaN 入力が NaN と判定され、NaN→有限値・∞への改変で検証が失敗する。非 NaN の精度・丸め・符号付きゼロも照合される。
- [ ] 非有限値処理の接点について方針の指定場所、出力値と状態の事後条件、RT 上の制約を記載し、採用する方針の代表ケースを検証する。
- [ ] AudioLens と Synvelis の consumer 検証を個別に記録する。AudioLens の f64 精度とコンテナ接続、Synvelis の RT と既存 PCM 経路をそれぞれ独立 oracle で確認する。

### 検証方法

Ruviform の正規 mise タスクと対象 package、case 名を実装時に確定する。Windows/macOS/Linux の OS-L1 で native witness、独立 oracle、意図的な改変の検出結果を記録する。局所形式検証を採用する場合は整数ビット転送と浮動小数点の分類を個別に扱う。CBMC の固定 NaN 表現によるビット一致を native の証拠から除外する。consumer の Required 未実施は NotRun と記録する。

### 変更してよい範囲 / 触らない範囲

Ruviform の既存 PCM 契約と共有検証支援を対象とする。採用クレート、API、共有設定の変更範囲は既存責務との照合後に確定する。AudioLens・Synvelis の実装変更は各リポジトリで追跡する。

### 着手条件（Blocked by）

なし。

### 統合・受入で関係する Issue（着手は止めない）

`scarecrow173/audio-lens#274`。共通契約の導入後に AudioLens の consumer 側適合証拠を記録する。

### 対象外

公開コンテナ API の変更、AudioLens の MP4 任意長定理、DSP 後の NaN の全ビット保存、consumer の製品方針の統一。

### 関連リンク

- `scarecrow173/audio-lens#274`（追跡 Issue）
- `scarecrow173/audio-lens PR #355`（一次資料と FFmpeg probe）
- `scarecrow173/audio-lens PR #353`、`scarecrow173/audio-lens PR #354`（native 反例と CBMC 診断）
- `scarecrow173/ruviform#1015`（共通の形式的検証方針）
