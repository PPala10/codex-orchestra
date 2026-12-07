#!/bin/bash

set -u

usage() {
  cat <<'USAGE'
Usage:
  delegate.sh models
  delegate.sh run [--model ID] [--conversation ID] [--timeout 2m] \
    [--file WORKSPACE_RELATIVE_FILE]... --prompt PROMPT

Run from the workspace whose explicitly selected files may be shared.
USAGE
}

fail() {
  printf 'delegate.sh: %s\n' "$1" >&2
  exit 2
}

find_agy() {
  if located=$(command -v agy); then
    case "$located" in
      /*) printf '%s\n' "$located" ;;
      *) printf '%s/%s\n' "$(pwd -P)" "$located" ;;
    esac
  elif [ -x "$HOME/.local/bin/agy" ]; then
    printf '%s\n' "$HOME/.local/bin/agy"
  else
    return 1
  fi
}

case "${1-}" in
  -h|--help) usage; exit 0 ;;
esac

agy_bin=$(find_agy) || {
  printf 'delegate.sh: agy is unavailable. Install the official Antigravity CLI and sign in through its interactive login flow.\n' >&2
  exit 127
}

command_mode=${1-}
if [ "$command_mode" = models ]; then
  [ "$#" -eq 1 ] || { usage >&2; exit 2; }
else
  [ "$command_mode" = run ] || { usage >&2; exit 2; }
  shift

  model=
  conversation=
  timeout=2m
  prompt=
  files=()
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --model|--conversation|--timeout|--file|--prompt)
        option=$1
        [ "$#" -ge 2 ] || fail "missing value for $option"
        value=$2
        shift 2
        case "$option" in
          --model) model=$value ;;
          --conversation) conversation=$value ;;
          --timeout) timeout=$value ;;
          --file) files+=("$value") ;;
          --prompt) prompt=$value ;;
        esac
        ;;
      --)
        shift
        [ "$#" -eq 1 ] || fail 'provide exactly one prompt after --'
        prompt=$1
        shift
        break
        ;;
      -*) fail "unknown option: $1" ;;
      *) fail 'expected --prompt PROMPT or -- PROMPT' ;;
    esac
  done
  case "$prompt" in
    *[![:space:]]*) ;;
    *) fail 'prompt must be nonblank' ;;
  esac
  [ -n "$timeout" ] || fail 'timeout must be nonblank'
  command -v jq >/dev/null 2>&1 || fail 'jq is required to validate Antigravity responses'
fi

caller_dir=$(pwd -P) || fail 'cannot determine physical working directory'
tmp_dir=$(mktemp -d "${TMPDIR:-/tmp}/agy-delegate.XXXXXX") || fail 'cannot create temporary directory'
cleanup() { rm -rf "$tmp_dir"; }
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

if [ "$command_mode" = models ]; then
  (cd "$tmp_dir" && "$agy_bin" models)
  exit $?
fi

work_dir="$tmp_dir/work"
mkdir -p "$work_dir" || fail 'cannot create isolated working directory'

if [ "${#files[@]}" -gt 0 ]; then
  command -v realpath >/dev/null 2>&1 || fail 'realpath is required to resolve input files'
  for relative in "${files[@]}"; do
    case "$relative" in
      ''|/*|..|../*|*/../*|*/..) fail "unsafe workspace-relative path: $relative" ;;
    esac
    source_path="${caller_dir%/}/$relative"
    [ -e "$source_path" ] || fail "input file does not exist: $relative"
    [ -f "$source_path" ] || fail "input is not a regular file: $relative"
    if ! canonical=$(realpath "$source_path" 2>/dev/null); then
      fail "cannot resolve input path: $relative"
    fi
    case "$canonical" in
      "${caller_dir%/}"/*) ;;
      *) fail "input resolves outside the physical workspace: $relative" ;;
    esac
    destination="$work_dir/$relative"
    destination_dir=${destination%/*}
    mkdir -p "$destination_dir" || fail "cannot stage input: $relative"
    cp "$canonical" "$destination" || fail "cannot stage input: $relative"
  done
fi

set -- --mode plan --sandbox --output-format json "--print-timeout=$timeout" "--print=$prompt"
[ -z "$model" ] || set -- "$@" "--model=$model"
[ -z "$conversation" ] || set -- "$@" "--conversation=$conversation"

cli_stdout="$tmp_dir/.agy.stdout"
cli_stderr="$tmp_dir/.agy.stderr"
(cd "$work_dir" && "$agy_bin" "$@") >"$cli_stdout" 2>"$cli_stderr"
cli_status=$?

if [ "$cli_status" -ne 0 ]; then
  [ ! -s "$cli_stderr" ] || cat "$cli_stderr" >&2
  if jq -e 'type == "object" and (.error | type == "string") and (.error | length > 0)' "$cli_stdout" >/dev/null 2>&1; then
    jq -r '.error' "$cli_stdout" >&2
  fi
  exit "$cli_status"
fi

if ! jq -e -s 'length == 1 and (.[0] | type == "object" and .status == "SUCCESS" and (.response | type == "string") and (.response | test("\\S")))' "$cli_stdout" >/dev/null 2>&1; then
  [ ! -s "$cli_stderr" ] || cat "$cli_stderr" >&2
  if jq -e -s 'length == 1 and (.[0] | type == "object" and (.error | type == "string") and (.error | length > 0))' "$cli_stdout" >/dev/null 2>&1; then
    jq -r '.error' "$cli_stdout" >&2
  else
    printf 'delegate.sh: Antigravity did not return one successful JSON response.\n' >&2
    [ ! -s "$cli_stdout" ] || cat "$cli_stdout" >&2
  fi
  exit 1
fi

cat "$cli_stdout"
