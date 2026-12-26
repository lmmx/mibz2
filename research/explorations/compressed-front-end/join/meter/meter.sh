#!/usr/bin/env bash
# meter.sh ARM SOURCE SET [KINDS]: every figure of J-protocol.md for an arm, into ../results/ARM.
#   SOURCE  the arm's source tree (read only); SET  wikidata, h06, guards, x4 (bytes only) or all
#   KINDS   of check,counts,model,bytes (all by default); JOBS  pieces at once (2)
# Stop it at any time and run the same line again: what is in ../results is not done twice.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
arm=$1 src=$2 kinds=${4:-check,counts,model,bytes}
sets=$3; [[ $sets == all ]] && sets="wikidata h06 guards x4"
"$here/prepare.sh"
exec 8> "$work/build.lock"; flock 8   # (one build at a time)
"$here/build.sh" "$arm" "$src"
flock -u 8
todo=$(mktemp "$work/todo.XXXXXX"); trap 'rm -f "$todo"' EXIT
for s in $sets; do
    if [[ ,$kinds, == *,check,* ]]; then
        for f in $([[ $s == guards ]] && echo text cargo rustc records random runs pattern onebyte || { [[ $s == x4 ]] || echo "$s"; }); do
            grep -qs "^$f " "$results/$arm/check.txt" && continue
            said=$("$work/bin/$arm/run" check "$(file "$f")" <(bzip2 -dc "$(file "$f")"))
            echo "$f $said" >> "$results/$arm/check.txt"
        done
    fi
    case $s in wikidata | h06 | x4) k=${kinds} ;; *) k=$(echo "$kinds" | sed 's/model//; s/bytes//') ;; esac
    python3 -B "$here/plan.py" "$s" "$work/lists" "$k" >> "$todo"
done
while read -r kind key rest; do
    grep -qsF "$key	" "$results/$arm/$kind.tsv" || echo "$arm $kind $key $rest"
done < "$todo" > "$todo.left"
mv "$todo.left" "$todo"
echo "$arm: $(wc -l < "$todo") pieces to do"
# (pieces of the slowest kinds take a minute or so each on a quiet core)
xargs -a "$todo" -r -P "${JOBS:-2}" -L 1 "$here/unit.sh"
