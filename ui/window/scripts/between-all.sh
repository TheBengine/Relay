#!/usr/bin/env bash
# scripts/between-all.sh <name> <noor> <mira> <jonas>: every part of compare/steps-between.js, each on rigs of its own, two at a time;
# present|rust for each person (noor's second PC is as mira's). Kept as compare/out/between/<name>-<part>/. PARTS="dm call" does only those.
set -uo pipefail
cd "$(dirname "$0")/.."
export N="$1" A="$2" M="$3" J="$4"
part() {
	i=$1; p=$2; export PEOPLE_PORT=$((${BASE_PORT:-53300} + 30 * i)); who=(noor=$A mira=$M jonas=$J)
	case $p in dm) only=dm/,message/,block/ ;; block) only=block/ ;; group) only=group/,status/ ;; two) only=two/; who=(noor=$A noor2=$M mira=$M) ;; *) only=$p/ ;; esac
	timeout 900 scripts/between.sh "$N-$p" "${who[@]}" -- --only $only > "compare/out/between/$N-$p.txt" 2>&1
}
export -f part; mkdir -p compare/out/between
i=0; for p in ${PARTS:-friends dm group call away two invite}; do echo "$i $p"; i=$((i + 1)); done | xargs -P "${JOBS:-3}" -L 1 bash -c 'part $0 $1'
