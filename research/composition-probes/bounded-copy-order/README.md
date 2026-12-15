# Distant donors, short queues

[Plan](PLAN.md) at `154f8f5d031b64e247a47df6f61d27b0da45b93f`. [First screen](screen.tsv) at `7d7cf6fa51210c4761d749ada34e0a660040432a`, then [construction](charge.tsv). One execution per stage. Local CPU only. Every comparison starts **after** acquisition of a verified compact history and its addresses. One block at a time, 431 blocks in order, pinned Wikidata ×1. No claim for an i9, a full decoder, invalid-stream handling, processor counters or generalisation.

## Why the batch is legal

A source is a first spelling of a closed frame. Every previous copy touching its interior lies wholly inside it. Thus the writer of any copied source byte either emitted a literal or issued an earlier copy of no greater length. The [original proof and checks](https://github.com/lmmx/mibz2/blob/a18959da0d325b17d8b65197d189c2b97771c46a/research/inverse-floor/lengths.rs) matter. A partial intersection would break the argument.

Give each copy the lexicographic key (ordinal divided into batches of 256, length grade, ordinal). A copy predecessor is either in an earlier batch or has a no larger grade in this batch and wins the tie. No edge list, prefix count or destination sort is needed in the timed bounded implementation. All 2,507,784 edges respect this order. **22 have equal length**. A test reverses a tie to expose a read before its writer.

Literal intervals and copy destinations partition the output. Processing the history from right to left allows a short literal write to extend leftward within a 32-byte guard. Its excess reaches only unprocessed positions or the guard, never the settled suffix. At each flush, all literal portions of its donors are available. Each fixed-end copy covers its interval exactly as a set. Its overlapping stores assign the same bytes, always from a disjoint source. The largest block uses a common 900,032-byte guarded buffer. The same 64-bit ordered consumer reads all outputs.

## What changed the time?

**First stage.** [Supplied schedules](replay.rs). Twelve retained rounds on one VM thread. Wall ms for 209,700,196 output bytes, with the complete order of arms in the TSV. Schedule payload follows III's convention, excluding spare capacity, top-level structures, allocator overhead and the oracle harness holding multiple arms. All expanded arms use the same gap list. C, L and V call the same variable-width copy loop, without reading grade stops. H and T consume the identical operands as L and V respectively, with fixed ends in six grades.

| Arm | Supplied order | Copy operation | Median ms |
|---|---|---|---:|
| N | Compact chronology including gaps | Variable | 34.8664 |
| C | Expanded chronology | Variable | 20.2025 |
| L | Whole block by grade | Variable | 15.1735 |
| V | Batches of 256 by grade | Variable | 14.2457 |
| H | Whole block by grade | Fixed ends and long tail | 14.3347 |
| T | Batches of 256 by grade | Fixed ends and long tail | 13.5259 |

Compute both differences inside each round. C−L was **5.1901 ms** (12/12 positive), L−H **0.7812 ms** (9/12). C−V was **6.0071 ms** (12/12), V−T **0.5900 ms** (10/12). The differences add per round, their medians need not add. Order alone captured most of the improvement. An order change alters locality and the sequence of variable lengths presented to the copy routine. This contrast does not separate the two.

C−H 5.9357 ms and C−T 6.6613 ms, both 12/12 positive. Median of (C−T) − 0.75(C−H) was **+2.1595 ms**. Bounded construction earned. N→C is **not** a pure order change. N decodes extensions, interleaves its gaps and uses variable gap writes.

**Second stage.** [Direct replay](charge.rs). One identical compact input for both arms, same guard and output fold. No expanded forms, gap table, grade schedule or separate compiler in this executable. B decodes the variable-length code, places literals as they arrive and appends one instruction to a lane. Flush and reuse the lanes after 256 copies or at block end. Scratch is seven 256-entry arrays of 64-bit operands and eight machine-word counters, **14,400 B total**. It is sized for the worst distribution. Allocation and first zeroing are outside timing for both reusable buffers. The 256 limit applies to the sum of pending entries.

| Comparison | N median | B median | Median paired N−B | Median paired B/N | Wins |
|---|---:|---:|---:|---:|---:|
| Compact input | 35.2608 ms | 29.4572 ms | 5.8534 ms | 0.83423 | 12/12 |

Pass under the local rule. B includes a change to literal deposition as well as reordering and instruction width. The [CJ book](https://github.com/lmmx/mibz2/blob/a18959da0d325b17d8b65197d189c2b97771c46a/research/inverse-floor/gradespay.rs) remains supplied at 33,386,139 B, largest block 286,897 B. For comparison, supplied C uses 46,252,167 B, H 46,264,235 B and T 46,470,399 B. The bounded replay avoids persisting the expanded version. It still issues **more** logical byte requests than N. Fresh bytes 23,069,887 become 59,744,928 requested and copies 186,630,309 become 205,359,956, 1.2642× output for each direction. These are operand totals, not bus traffic.

**After the screen.** [Read-only counts](describe.rs), no timing. Of 1,962,331 copies, the largest block has 16,688. Natural order has 1,537,730 maximal runs of a single grade. There are 53,310 nonempty lanes in 7,794 batches, against 1,646 nonempty lanes over whole blocks. Of 149,810,023 logical bytes borrowed from earlier copies, 46,833,407 lie in the same batch and **102,976,616** cross batches. Those older bytes remain in the output loan. A bound on the pending instructions says little about the length of time to keep their sources.

[III's CK](https://github.com/lmmx/mibz2/blob/3be538692a6b1f80e1e3c9fec449ff8cf8e027d4/research/inverse-floor/PLAN.md) reports no clear wall saving from the much earlier prepared-weight boundary. The two results can both hold. This screen earns a question about issue during acquisition, not a claim that delayed replay changes the cost of finding a first use.

## Reproduce

Linux x86-64, VM Xeon Platinum 8573C, taskset CPU 2, Rust 1.99.1 targeting Skylake, GCC 14.2, Python 3.12.14. About 100 local CPU seconds including preparation and checks. No change to the installed runtime. Use an empty private tree. Run from the repository root with the pinned input and the exact source object available locally.

```sh
set -eu
p=research/composition-probes/bounded-copy-order
d=$(mktemp -d)
git cat-file -e a18959da0d325b17d8b65197d189c2b97771c46a^{commit}
bash "$p/prepare.sh" "$d"
taskset -c 2 bash "$p/run.sh" "$d" > "$d/screen.tsv"
taskset -c 2 bash "$p/run.sh" "$d" charge > "$d/charge.tsv"
python3 -B "$p/score.py" "$p/screen.tsv" "$p/charge.tsv"
CJ="$d/deps" rustc --edition 2021 -O "$p/describe.rs" -o "$d/describe"
"$d/describe" "$d/joined.bin"
```

The commands reproduce a completed experiment. Score the retained rows with the last Python command, substituting the new paths to inspect a reproduction. Use another allowed CPU if necessary and report the changed environment separately.

[Preparation](prepare.sh) ran III's pinned pivot and joined generators in scratch. The alternative file had SHA-256 `5563e3a2a76e15132cb5f3568d2119f086cd121eb4001f2c3afd19741ab4c0a4`. [Runner](run.sh) extracts the original code for compact chronology, fixed ends, gap deposition and consumer. It verifies both supplied files before any replay. A negative setup check initially caught shell status masking a first hash failure when the second file matched when called within an `if`. Fixed before compiling or timing, then both bad inputs refused independently. Four tests per executable, including the source module's two tests. Every arm passed a full byte comparison to libbz2 before timing. All 96 recorded rows agree on byte count and ordered fold 9775254206421024466. The hash checks limit this research driver to the trusted inputs. No new unsafe code.
