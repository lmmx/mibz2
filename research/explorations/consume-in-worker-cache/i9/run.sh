#!/usr/bin/env bash
# bench-consume-in-worker-cache-i9 (claim consume-in-worker-cache; research only, decides nothing
# in production): the per-block consumer on the decoding worker against decode_parallel then
# consume, on the i9, in a default and a 32-byte branch-aligned build. Rule frozen in
# research/explorations/consume-in-worker-cache/i9/README.md before this recipe was queued.
#  1. exactness: decoded bytes and each consumer's deliverable on every arm against libbzip2's
#     output under the sequential reference consumer, at 1 and 10 threads (default build);
#  2. timing: Wikidata x4 and text x4, 1/4/7/10 threads, consumers hash/nl/tok, every arm,
#     ROUNDS rounds with the arm order rotated each round;
#  3. if this user may count them: memory-controller bytes per output byte (perf stat -a,
#     uncore_imc) for dp+par and cb, hash consumer, 7 and 10 threads (informational).
# One new directory per attempt under target/consume-in-worker-cache-i9/, one tarball back.
set -euo pipefail
ROUNDS=${ROUNDS:-10}
export RUSTUP_TOOLCHAIN=1.99.1
ROOT=$PWD
HERE=$ROOT/research/explorations/consume-in-worker-cache
BASE=2e84279f5e9a5a49127277e3f813238f97199195   # the hooked decoder's base (master, 18 Dec)
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
TEXT_SHA=b8e4b956942d1ff8b6e12616a211b4eaf01c7710d15a2f708faca21f4964d3a7
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"
THREADS=(1 4 7 10)

W="$ROOT/target/consume-in-worker-cache-i9"
mkdir -p "$W"
O="$W/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$O"
B="$W/build-$(basename "$O")"
mkdir "$B"

exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
logger=$!

finish() {
  rc=$?
  [[ -s "$O/outcome.txt" ]] || echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  [ -d "$B/wt" ] && git -C "$ROOT" worktree remove --force "$B/wt" >/dev/null 2>&1 || true
  git -C "$ROOT" worktree prune || true
  rm -f "$HERE/harness/mibz2-hooked"
  rm -rf "$B"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT
void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

echo "bench-consume-in-worker-cache-i9 at $(git rev-parse HEAD): ROUNDS=$ROUNDS"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
git rev-parse HEAD > "$O/commit.txt"
command -v bzip2 >/dev/null || void "bzip2 is not installed"
if [ ! -f "$CORPUS" ] || [ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" != "$CORPUS_SHA" ]; then
  bash bench/corpus.sh
fi
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is not the pinned corpus"
cat "$CORPUS" "$CORPUS" "$CORPUS" "$CORPUS" > "$B/wikidata-x4.bz2"
sh "$HERE/gen-text.sh" "$B/text" > "$O/text.sha256"
[ "$(sha256sum < "$B/text/text.bz2" | cut -d' ' -f1)" = "$TEXT_SHA" ] || void "text.bz2 is not the pinned corpus"
cp "$B/text/text-x4.bz2" "$B/text-x4.bz2"
sha256sum "$B"/*.bz2 | sed "s#$B/##" | tee "$O/corpora.sha256"

git -C "$ROOT" worktree add -q "$B/wt" "$BASE"
git -C "$B/wt" apply "$HERE/hook.patch"
git -C "$B/wt" diff --stat | tee "$O/hook.stat"
ln -sfn "$B/wt" "$HERE/harness/mibz2-hooked"
(cd "$HERE/harness" && cargo build --release --target-dir "$B/default")
(cd "$HERE/harness" && RUSTFLAGS="$ALIGN" cargo build --release --target-dir "$B/jcc32")
sha256sum "$B"/default/release/ciwc "$B"/jcc32/release/ciwc | sed "s#$B/##" | tee "$O/binaries.sha256"
lscpu > "$O/lscpu.txt" || true
cat /sys/kernel/mm/transparent_hugepage/enabled > "$O/thp.txt" 2>/dev/null || true

echo "== 1. exactness"
for c in wikidata-x4 text-x4; do
  bzip2 -dc "$B/$c.bz2" > "$B/$c.ref"
  "$B/default/release/ciwc" check "$B/$c.bz2" "$B/$c.ref" 1,10 > "$O/exact-$c.txt" \
    || void "exactness failed on $c (exact-$c.txt)"
  grep -c EXACT "$O/exact-$c.txt"
  rm -f "$B/$c.ref"
done

echo "== 2. timing"
printf 'build\tcorpus\tround\tw\tconsumer\tarm\twall_ms\tuser_ms\tsys_ms\tminflt\tout_bytes\n' > "$O/timing.tsv"
for build in default jcc32; do
  for c in wikidata-x4 text-x4; do
    for t in "${THREADS[@]}"; do
      for k in hash nl tok; do
        "$B/$build/release/ciwc" time "$B/$c.bz2" "$t" "$ROUNDS" "$k" | tail -n +2 \
          | sed "s/^/$build\t$c\t/" >> "$O/timing.tsv"
      done
      echo "$build $c $t done"
    done
  done
done

echo "== 3. memory-controller bytes (informational)"
IMC="uncore_imc/data_reads/,uncore_imc/data_writes/"
if perf stat -a -x, -e "$IMC" -o "$O/imc-check.csv" -- sleep 0.2 2>/dev/null; then
  for t in 7 10; do
    for arm in dp+par cb; do
      perf stat -a -x, -e "$IMC" -o "$O/imc-w$t-$arm.csv" -- \
        "$B/default/release/ciwc" time "$B/wikidata-x4.bz2" "$t" 5 hash "$arm" > "$O/imc-w$t-$arm.tsv"
    done
  done
else
  echo "uncore_imc not countable by this user; skipped" | tee "$O/imc-skipped.txt"
fi

python3 "$HERE/summarise.py" "$O/timing.tsv" > "$O/summary.tsv"
cat "$O/summary.tsv"
python3 "$HERE/i9/score.py" "$O/summary.tsv" | tee "$O/outcome.txt"
