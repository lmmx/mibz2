#!/usr/bin/env bash
# Same released whole-output timer on each side. Do all preparation outside it.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; label=$3 ;;
    child) [[ $# == 4 && $3 == 10 ]] || exit 2; label=$2 ;;
    *) exit 2 ;;
esac
case "$label" in
    plain-[DJ]|matched-[DJ]|trial-[DJ]) ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
base="$root/target/sq-i9/$pin"
dir="$base/$label"
cd "$root"
if [[ $1 == validate ]]; then
    python3 -BS "$here/cache.py" "$pin" "$label" >&2
    exec "$dir/ab" validate --arms mibz2-whole
fi
# ab validates every label before launching a grid. A missing executable
# after validation is a failure. Never compile on the child path.
[[ -x $dir/ab && -s $dir/manifest && -s $dir/parity.json ]] || exit 2
file=$4
case "$file" in
    research/composition-probes/prefix-budget-placement/wikidata-x4.concat)
        bytes=838800784
        file="$base/joined/wikidata-x4.bz2"
        [[ -f $file ]] || python3 -BS "$here/cache.py" "$pin" join >&2
        [[ $(stat -c '%s/%d/%i/%y/%z' "$file") == "$(<"$base/joined/stat")" ]] || exit 2
        ;;
    corpora/wikidata.bz2) bytes=209700196 ;;
    research/composition-probes/whole-pool-parallel-copy/text-x8.bz2) bytes=63501400 ;;
    research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2) bytes=7937675 ;;
    research/pooled-division/corpora/random.bz2) bytes=2000000 ;;
    *) exit 2 ;;
esac
[[ ${AB_SHA256:-0} == 0 && ${AB_MACHINE_STATE:-0} == 0 ]] || exit 2
line=$("$dir/ab" child mibz2-whole 10 "$file")
# Hash after the child so the registered prespin is not followed by a
# whole-binary digest. Fail instead of emitting a sample on any mismatch.
(cd "$dir" && sha256sum --quiet --check manifest)
[[ $line == \{*\} && $line != *$'\n'* ]] || exit 2
printf '%s\n' "$line" | python3 -BS -c '
import json, sys
data = json.load(sys.stdin)
if data["err"] != "" or data["out"] != int(sys.argv[1]) or data["sha256"] is not None:
    raise SystemExit("unexpected whole-output record")
' "$bytes"
printf '%s\n' "$line"
