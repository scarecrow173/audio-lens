#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
source tools/test-tmp.sh

failures=0

assert_eq() {
    local expected="$1"
    local actual="$2"
    local label="$3"
    if [ "$expected" != "$actual" ]; then
        echo "not ok - $label: expected <$expected>, got <$actual>" >&2
        failures=$((failures + 1))
    fi
}

unset AL_TEST_TMP
parse_test_tmp_args al-gui -- --test-tmp evil-dir
assert_eq "" "${AL_TEST_TMP-}" "post-separator --test-tmp does not export"
assert_eq "4" "$TEST_TMP_ARGS_COUNT" "post-separator --test-tmp argument count"
assert_eq "al-gui" "${TEST_TMP_ARGS[0]}" "post-separator --test-tmp arg 0"
assert_eq "--" "${TEST_TMP_ARGS[1]}" "post-separator --test-tmp arg 1"
assert_eq "--test-tmp" "${TEST_TMP_ARGS[2]}" "post-separator --test-tmp arg 2"
assert_eq "evil-dir" "${TEST_TMP_ARGS[3]}" "post-separator --test-tmp arg 3"

unset AL_TEST_TMP
parse_test_tmp_args al-gui -- --test-tmp=evil-dir
assert_eq "" "${AL_TEST_TMP-}" "post-separator --test-tmp=value does not export"
assert_eq "3" "$TEST_TMP_ARGS_COUNT" "post-separator --test-tmp=value argument count"
assert_eq "al-gui" "${TEST_TMP_ARGS[0]}" "post-separator --test-tmp=value arg 0"
assert_eq "--" "${TEST_TMP_ARGS[1]}" "post-separator --test-tmp=value arg 1"
assert_eq "--test-tmp=evil-dir" "${TEST_TMP_ARGS[2]}" "post-separator --test-tmp=value arg 2"

unset AL_TEST_TMP
parse_test_tmp_args al-gui --test-tmp fixture-tmp -- --test-threads=1
expected_tmp="$(node -e 'process.stdout.write(require("node:path").resolve(process.argv[1]))' fixture-tmp)"
assert_eq "$expected_tmp" "${AL_TEST_TMP-}" "pre-separator --test-tmp exports absolute path"
assert_eq "3" "$TEST_TMP_ARGS_COUNT" "pre-separator argument count"
assert_eq "al-gui" "${TEST_TMP_ARGS[0]}" "pre-separator arg 0"
assert_eq "--" "${TEST_TMP_ARGS[1]}" "pre-separator arg 1"
assert_eq "--test-threads=1" "${TEST_TMP_ARGS[2]}" "pre-separator arg 2"

unset AL_TEST_TMP
parse_test_tmp_args
assert_eq "" "${AL_TEST_TMP-}" "no arguments do not export"
assert_eq "0" "$TEST_TMP_ARGS_COUNT" "no arguments keep empty remainder"

if [ "$failures" -ne 0 ]; then
    exit 1
fi
echo "test-tmp parser tests: ok"
