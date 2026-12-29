#!/usr/bin/env bash
# Shows that ci/guard-check.sh splits its guards soundly and refuses what it should, and that
# its proof of the partition fails on planted faults. Builds nothing.
set -u
cd "$(dirname "$0")/.."
unset PART PARTS

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# A cargo that only leaves a mark: nothing here may reach a build.
printf '#!/bin/sh\ntouch "%s/built"\nexit 1\n' "$tmp" >"$tmp/cargo"
chmod +x "$tmp/cargo"
export PATH="$tmp:$PATH" REPORT="$tmp/report.md" LOGS="$tmp/logs"

status=0
# expect CODE TEXT COMMAND...: the command ends with CODE, says TEXT and builds nothing.
expect() {
  local code=$1 text=$2 out got
  shift 2
  out=$("$@" 2>&1)
  got=$?
  if [ "$got" != "$code" ] || [[ $out != *"$text"* ]] || [ -e "$tmp/built" ]; then
    echo "FAIL: $* (exit $got, expected $code with '$text')"
    echo "$out"
    rm -f "$tmp/built"
    status=1
  else
    echo "ok: $*: $(printf '%s\n' "$out" | head -n 1 | cut -c1-150)"
  fi
}

guards=$(bash -c 'source ci/guard-check.sh; printf "%s\n" "${CASES[@]}" | cut -d"|" -f1 | sort -u | wc -l')
guards=$((guards))
over=$((guards + 1))

for n in 1 2 3 "$over"; do
  expect 0 "$n parts hold every row" ci/guard-check.sh --check-parts "$n"
done

expect 2 "together" env PART=1 ci/guard-check.sh
expect 2 "together" env PARTS=3 ci/guard-check.sh
expect 2 "whole numbers" env PART=one PARTS=3 ci/guard-check.sh
expect 2 "whole numbers" env PART=1 PARTS=2.5 ci/guard-check.sh
expect 2 "whole numbers" env PART= PARTS=3 ci/guard-check.sh
expect 2 "whole numbers" env PART=1 PARTS=0 ci/guard-check.sh
expect 2 "whole numbers" env PART=-1 PARTS=3 ci/guard-check.sh
expect 2 "whole numbers" env PART=0 PARTS=3 ci/guard-check.sh
expect 2 "outside 1..3" env PART=4 PARTS=3 ci/guard-check.sh
expect 2 "holds no guard" env PART="$over" PARTS="$over" ci/guard-check.sh
expect 2 "only arguments" ci/guard-check.sh --check-part 3

# Planted faults: part_rows is replaced by one that is wrong in one way, and the proof is run.
plant() { # body of the wrong part_rows
  bash -c 'source ci/guard-check.sh
    eval "real_$(declare -f part_rows)"
    # The first guard with two rows, and its second row.
    two=$(printf "%s\n" "${CASES[@]}" | cut -d"|" -f1 | awk "seen[\$0]++ == 1" | head -n 1)
    second=$(printf "%s\n" "${CASES[@]}" | grep "^$two|" | sed -n 2p)
    home=1
    until real_part_rows "$home" 3 | grep -q "^$two|"; do
      home=$((home + 1))
      [ "$home" -le 3 ] || { echo "guard-parts-test: no part of 3 holds the guard $two" >&2; exit 1; }
    done
    other=$((home % 3 + 1))
    eval "part_rows() { $1; }"
    check_parts 3' plant "$1"
}
# shellcheck disable=SC2016 # expanded inside plant
{
  expect 1 "every row of CASES exactly once" plant 'real_part_rows "$1" "$2" | grep -v "^$two|"'
  expect 1 "guard in more than one part" plant 'real_part_rows "$1" "$2"; if [ "$1" = "$other" ]; then real_part_rows "$home" "$2" | grep "^$two|"; fi'
  expect 1 "guard in more than one part" plant 'real_part_rows "$1" "$2" | grep -vxF -- "$second"; if [ "$1" = "$other" ]; then printf "%s\n" "$second"; fi'
}
exit $status
