# 最終判定から除外した native 試行

この試行は mutation-check.mjs と同時に開始してしまったため、対応する source が固定されていない。check の exit 0 は最終検証へ使わない。lint の dead-code failure は writer-header mutation が byte_rate field の使用を外した状態に対応する。正規 native 検証は全 mutation の byte-for-byte 復元完了後にやり直し、親 directory の native-checks.json に記録する。
