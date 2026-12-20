# Bash 3.2+ (macOS /bin/bash) compatible helpers for test fixture tmp dirs.
# Bash 3.2 treats empty arrays as unbound under `set -u`; callers must expand
# TEST_TMP_ARGS only after checking TEST_TMP_ARGS_COUNT. It also treats `$@`
# as unbound when there are no positional parameters, so callers pass arguments
# with the `${1+"$@"}` idiom.

# Parse `--test-tmp <dir>` and `--test-tmp=<dir>` out of the arguments.
# Parsing stops at the first `--`; it and all remaining arguments are preserved
# verbatim in TEST_TMP_ARGS. A selected directory is resolved to an absolute
# path and exported as AL_TEST_TMP.
parse_test_tmp_args() {
    TEST_TMP_ARGS=()
    TEST_TMP_ARGS_COUNT=0
    local test_tmp=""

    while [ "$#" -gt 0 ]; do
        case "$1" in
            --)
                while [ "$#" -gt 0 ]; do
                    TEST_TMP_ARGS[$TEST_TMP_ARGS_COUNT]="$1"
                    TEST_TMP_ARGS_COUNT=$((TEST_TMP_ARGS_COUNT + 1))
                    shift
                done
                ;;
            --test-tmp)
                if [ "$#" -lt 2 ] || [ -z "$2" ]; then
                    echo "error: --test-tmp requires a directory" >&2
                    return 2
                fi
                test_tmp="$2"
                shift 2
                ;;
            --test-tmp=*)
                test_tmp="${1#--test-tmp=}"
                if [ -z "$test_tmp" ]; then
                    echo "error: --test-tmp requires a directory" >&2
                    return 2
                fi
                shift
                ;;
            *)
                TEST_TMP_ARGS[$TEST_TMP_ARGS_COUNT]="$1"
                TEST_TMP_ARGS_COUNT=$((TEST_TMP_ARGS_COUNT + 1))
                shift
                ;;
        esac
    done

    if [ -n "$test_tmp" ]; then
        test_tmp="$(node -e 'process.stdout.write(require("node:path").resolve(process.argv[1]))' "$test_tmp")" || return 1
        export AL_TEST_TMP="$test_tmp"
    fi
}
