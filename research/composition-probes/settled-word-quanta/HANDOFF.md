# Settled word quanta handoff

Stopped at the owner's request on 26 December 2026 at 12:57 UTC.
Branch `research/settled-word-quanta`. Investigation
`decoder-composition--settled-word-quanta`. The research is
partial. **No i9 attempt has run and no speedup is established.**
The target remains 83.8800784 ms for 838,800,784 fresh bytes
with ten workers, against the historical 125.7675 ms reference.
The [log](LOG.md) records the freezes, forecast misses and corrections.
The earlier document named HANDOFF.md is now [CRC-HANDOFF.md](CRC-HANDOFF.md).

## Best result and exact source

**LB64** is the strongest complete static result. Its implementation
landed at [64e0ed4ad7087948e78424c8c755e9b0955a2850](https://github.com/lmmx/mibz2/commit/64e0ed4ad7087948e78424c8c755e9b0955a2850).
The complete decision is pinned at
[4bf55f00c0b1ef50f1e88ed27225da9d46bfabf6](https://github.com/lmmx/mibz2/commit/4bf55f00c0b1ef50f1e88ed27225da9d46bfabf6).
Use that second commit for the verified checkpoint. The generated
unobserved patch is `v7-code-LB64.patch` under base
`1e842bc17d6df7b4390ad546ab805a904e9376f2` in the
[recovery files](results/recovery/README.md). Its SHA-256 is
`f43c495b8a21e051f22759c571739177dd44b454ca152c8ad7c856458505007d`.

The width class assigned at seal supplies the short address and
length. The vectors used for raw RLE1 quartet checks also give
a word CRC contribution. After editing, a copy past 128 bytes
triggers both the continuation and the decision to skip the
word in the CRC scan. Recompute edited contributions. Offset
proves one bound per eight short codes. LB64 retains the view
and action cursor across runs within a page. See the
[proof](MOMENT.md), [page rules](PAGES.md), [exact receipts](results/f23/lb64-exact.json)
and [decision](results/f23/decision.json).

| Held Wikidata x4 saved ms | D | J |
|---|---:|---:|
| LB64 incremental over Offset | +0.13384 | +0.13384 |
| LB64 complete estimate | +0.83957 | +0.59692 |
| LB64 stress, 90% credit and 125% cost | −0.64432 | −1.00237 |

All four LB64 builds passed the per-block, ten-worker, public API,
CRC, boundary and 425 mutation checks. D is the default code layout
and J uses 32-byte branch alignment. These are estimates from
counts and compiler output. Hardware overlap could erase the gain.
Do not add the separate Compact, Heads1024 or OneElseFull increments.

## Rebuild and check LB64

Run these in a disposable checkout of this research branch from
the repository root. The scripts export the pinned Rust sources
into SQ_DIR. They require Git objects for the two source pins and
bench-data `21f17ee6f953542e4b5af5fb3642739f47c90245`, Python
3.11+, NumPy, libbzip2, GNU objdump, a populated locked offline
Cargo cache including safe_arch 0.7.4, and rustc 1.99.1
`58cf8f9c35b355199727627d07ae34a4e2846d67`. The matched AOT
witness needs AVX2, PCLMULQDQ, SSE4.1 and SSSE3. Use an appropriate
host. No timing or counters on cloud machines.

```sh
set -eu
p=research/composition-probes/settled-word-quanta
export SQ_DIR="$(mktemp -d)" OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
saved=$(mktemp -d)
tar -xzf "$p/results/recovery/counters.tar.gz" -C "$saved"
cp -R "$saved"/batch-Offset-* "$SQ_DIR/"
python3 "$p/lab.py"
python3 "$p/census.py"
for c in c07 c06 c05 c04 c03 c02 c01; do
    python3 "$p/lab.py" --chunk "$c"
    python3 "$p/census.py" --corpus "$c"
done
python3 "$p/mutants.py"
python3 "$p/direct.py" code --arm FIUW8 --prepare
python3 "$p/batch.py" code --arm Offset --prepare
python3 "$p/page_trial.py" code --arm LB64 > "$SQ_DIR/f23-code.out"
python3 "$p/page_trial.py" verify --arm LB64
python3 "$p/page_trial.py" verify --arm LB64 --portable
python3 "$p/page_counts.py" --verify --arm LB64 > "$SQ_DIR/lb64-exact.json"
cmp "$SQ_DIR/lb64-exact.json" "$p/results/f23/lb64-exact.json"
```

The two preparation commands reconstruct the parent source for
the patch guards. The archived Offset tables are comparison inputs.
For the full lowering replay use [F17](BATCH.md), [F18](WINDOWS.md),
[F21](BOUNDS.md) and [F22](PAGE-PRICES.md) with their original
inputs and binaries. [F23](PAGES.md) used all three arms.
Compiler paths can affect binary digests.

## The existing hardware PR

[PR #4101](https://github.com/lmmx/mibz2/pull/4101) is separate.
It contains **FIUW8** at candidate
`cc72fecad8c00cb0d13c15f37cb7e8a85010cfcf` on the same source
base. The review and registration head is
`2622ecdb078cb9ca929df0aae9b64ebec7b879c0` on
`research/settled-word-quanta-i9`. Registration SHA-256
`d5cdca5726075504060da1e47421f2d9d2a2ece86f931b0790587d340b47ea49`.
The pinned recipe is `bench-settled-word-quanta-i9`.
No change, replacement, closure, merge or queue action on handoff.

* CI was requested once and [passed](results/f14/checks.json).
  Last observation had eight green workflows and **no independent
  review**. Its matching queue row is a validation input on the PR
  only. No live grant or default-branch queue entry was made.
  A positive independent review at that exact SHA and a separate
  grant are required for any future dispatch. Never self-review.
* The PR's original held saving of 0.430 / 0.188 ms predates
  [the F18 correction](WINDOWS.md) for omitted loads in the mixed
  CRC paths. The revised estimate is **0.356 / 0.114 ms**.
  Original held stress was −1.012 / −1.371 ms. Preserve the
  frozen API ratios of 0.996 / 0.998, the two 24-round batches,
  and one attempt with no rerun. Three external streams pay for
  speculative seeds. A portable software path is only an oracle.
  The topology test failed on both stock and trial with five
  visible CPUs under quota four and passed with affinity 0–3.
* To reproduce FIUW8 correctness use the fixture setup above,
  then `python3 "$p/direct.py" verify --arm FIUW8` and the same
  command with `--portable`. For parser-only validation at the
  **review SHA**, use `just validate-bench-settled-word-quanta-i9`
  and the [six-build instructions](i9/README.md#reproduce-without-measuring).
  Keep the PR exactly as it is.

## Stops and incomplete checks

Eleven committed lists priced **513 choices** before 28 builds.
The early scalar, grouped and translated ordinal variants lost
their gains to dispatch, construction and CRC costs. The two
literal classifiers lost after lowering. Extra tail fields and
counted copies, OmitPair and both follower guesses failed their
incremental tests. The [repeated edit study](REUSE.md) passed all
twelve builds, best weaker held increment +0.06276 ms for
OneElseFull over Offset. The four [debug checks](results/f20/debug.txt)
also finished. Keep the stopped mechanisms in [the original scope](README.md#relevant-earlier-work)
closed, including the owner's parked caller-buffer proposal.

The final [F35 static comparison](results/f35/static.json)
rejects both Many and Look8. **Only Many D AOT and D portable**
completed verification. Both Many J builds were interrupted
by the owner's stop. All four Look8 verification cells are
unstarted. The [interruption record](results/f35/interrupted/README.md)
links raw logs and precise losses. No final combined verification,
physical time, hardware win, production change or release.

## Exact next step for the successor

Read current rules and live holds with
`python3 frontier/tools/frontier.py brief --rules --can shell,rust,python,git,repo-write,long-context`.
Acquire the applicable continuation hold before any work. The
old session is ending. Keep the single investigation and the
original price and decision rules. Leave #4101 untouched.

If resuming the outstanding verification, finish the six missing
F35 cells. In the original SQ_DIR the two verify transcripts each
end after Many D. In a fresh directory use the above setup,
add c00 and restore the saved F35 deltas as below. The full
`follow_check.py` collector also checks local executable hashes,
so a new machine without the D executables must regenerate both
D witnesses and the logs. These are correctness runs only.

```sh
# Fresh SQ_DIR, after the LB64 setup above
python3 "$p/lab.py" --chunk c00
python3 "$p/census.py" --corpus c00
cp "$saved"/f35-delta-*.jsonl "$SQ_DIR/"
python3 "$p/follow_trial.py" verify > "$SQ_DIR/f35-verify-aot.out"
python3 "$p/follow_trial.py" verify --portable > "$SQ_DIR/f35-verify-portable.out"
python3 "$p/follow_check.py"
python3 "$p/follow_screen.py" --final
```

With the original SQ_DIR and its two D executables instead,
append `verify --arm Many --layout J` and `verify --arm Look8`
to the AOT log using `follow_trial.py`. Append both commands
with `--portable` to the portable log. Run the same two final
collectors. Do not overwrite the archived partial status or
interpret completion as permission for a hardware submission.
