# Mutation lane: intra-chunk cursor arithmetic

この directory は finite-shape cursor/order oracle に対する production mutation verification の証跡である。mutation 本体、実行コマンド、exit code、assertion failure、byte-for-byte revert、post-revert lane は `../verification.md` に集約する。

第一候補の intra-chunk cursor arithmetic mutation を使う。`append_chunk_samples` の checked add は残し、加算 base を現在 cursor `offset` から chunk base `chunk_offset` へ壊す。これは overflow rejection を残したまま ordered concatenation/cursor arithmetic を壊す mutationであり、runner/compile error や timeout ではなく assertion failure で検出されることを確認する。
