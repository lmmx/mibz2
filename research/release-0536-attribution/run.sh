#!/usr/bin/env bash
# Attribution of a §3.5 loss on unchanged code (README.md: prepared, not run, and not queued). Research only.
#   run.sh            the run on the i9, about 20 minutes
#   run.sh validate   the scorer's self-test, and the patch applies to the candidate
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
BASE=de62367f42d7912b58bc93cbffe32e556aa2a11a      # v0.5.35
CANDIDATE=06f2cce2d3761bfaf1ba151aa2fd870a1956e42b # 0.5.36's first candidate: retired, not to be timed again
CORPUS=corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
for pin in "$BASE" "$CANDIDATE"; do
  git cat-file -e "$pin^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$pin"
done

# source ARM: that arm's tree at $S. One path for all, so no build differs by its directory's name
source_of() {
  rm -rf "$S"
  mkdir -p "$S"
  case $1 in base) pin=$BASE ;; *) pin=$CANDIDATE ;; esac
  git archive "$pin" | tar -xm -C "$S"
  [ "$1" != corrected ] || patch -s -p1 -d "$S" < "$here/corrected.patch"
}

if [ "${1:-run}" = validate ]; then
  python3 -B -I "$here/score.py" selftest
  S=$(mktemp -d)/src
  source_of corrected
  rm -rf "$(dirname "$S")"
  echo "validate-release-0536-attribution: scorer verdicts and patch valid"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
echo "$CORPUS_SHA  $CORPUS" | sha256sum -c - || { echo "$CORPUS is missing or not the pinned corpus"; exit 1; }
W=$PWD/target/release-0536-attribution
mkdir -p "$W"
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O" "$O/bin"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
outcome="INCOMPLETE: stopped before scoring (console.log)"
finish() {
  rc=$?
  echo "$outcome" > "$O/outcome.txt"
  echo "release-0536-attribution: OUTCOME: $outcome"
  rm -f "$O"/bin/{ab-base2,ab-candidate2,driver} # copies, named in binaries.sha256
  exec 1>&3 2>&4
  wait 2> /dev/null || true
  bash bench/bundle.sh "$O"
  exit "$rc"
}
trap finish EXIT

git rev-parse HEAD > "$O/commit.txt"
printf 'base %s\ncandidate %s\ncorrected %s with corrected.patch\n' "$BASE" "$CANDIDATE" "$CANDIDATE" > "$O/arms.txt"
cp "$here/corrected.patch" "$O/"
lscpu > "$O/lscpu.txt"
grep -q "i9-10900K" "$O/lscpu.txt" || { outcome="REFUSED: not the i9-10900K"; exit 1; }
env | grep -E '^(CARGO_|RUST)' > "$O/cargo-env.txt" || true

S=$W/src
for arm in base candidate corrected; do
  source_of "$arm"
  (cd "$S" && CARGO_TARGET_DIR="$W/build-$arm" cargo build -q --release --locked --example ab)
  cp "$W/build-$arm/release/examples/ab" "$O/bin/ab-$arm"
done
cp "$O/bin/ab-base" "$O/bin/ab-base2"
cp "$O/bin/ab-candidate" "$O/bin/ab-candidate2"
cp "$O/bin/ab-base" "$O/bin/driver"
(cd "$O/bin" && sha256sum -- *) | tee "$O/binaries.sha256"
python3 -B -I "$here/score.py" layout "$O"/bin/ab-{base,candidate,corrected} | tee "$O/layout.txt" ||
  { outcome="INVALID: the builds do not have the registered layouts (layout.txt)"; exit 1; }

arms=$(for a in base base2 candidate candidate2 corrected; do printf 'mibz2@%s,' "$O/bin/ab-$a"; done)
mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$O/bin/driver" --family pinned --threads 8)
# the gate's own placement, held spinner and settle at this cell; 60 rounds balance five arms' positions
"$O/bin/driver" run "$O/runs.jsonl" --arms "${arms%,}" --threads 8 --rounds 60 --spread \
  --hold-cpu auto --hold-max-threads 10 "${settle[@]}" "$CORPUS"
python3 -B -I "$here/score.py" score "$O/runs.jsonl" | tee "$O/score.txt" || { outcome="INVALID: score.txt"; exit 1; }
outcome=$(tail -n 1 "$O/score.txt")
