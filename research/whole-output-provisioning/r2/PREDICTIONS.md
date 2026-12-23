# Frozen before the main data (22 December 2026)

Source pin for every arm: `7dd82f53c5ea4aa477bbfb821487083e19020d2f` (master after the 0.5.35 merge; `src/` is 0.5.35's).
Seen before this was written: one smoke pair per corpus (`results/smoke.jsonl`), which showed
exact bytes and Wikidata x4 API 333 to 315 ms, distinct 515 to 474 ms. No reuse arm had run.

## A. VM reuse factorial (4 forced workers, direct route, one binary per build)

Factors: `B` caller-owned destination, `S` kept per-worker scratch and block buffers, `W` kept
threads. All eight combinations, plus `P` (fresh destination, pages requested in batches). One
process per arm: a first pass, then three repeats. Six rotated rounds, default and jcc32.
Corpora: Wikidata x4, 1,200 distinct Wikidata blocks, 64 distinct 2 MB files.

Read: call time, paired by round with the all-fresh arm's same pass kind. First and repeat are
separate. The free of a fresh output is outside the call and reported beside it.

| arm | Wikidata x4 repeat | distinct repeat | 64 small files repeat |
|---|--:|--:|--:|
| B | 0.80 | 0.83 | 0.97 |
| S | 0.97 | 0.97 | 0.65 |
| W | 1.00 | 1.00 | 0.97 |
| BSW | 0.77 | 0.80 | 0.60 |
| P | 0.955 | 0.95 | 1.00 |

First pass: every arm within 0.98-1.02 of all-fresh on the large files.

**Rule.** "The buffer alone gets most of the win" on a corpus means B's repeat saving is at
least two thirds of BSW's, in both builds. The large files decide what API to propose; the
small files are reported and can add a caveat, not reverse it.

**Recoverable memory cost, matched.** The all-fresh arm minus `B` at repeat: same binary, same
entry, same work, only the destination's pages differ. That is the figure to use in place of
any comparison between `decode_parallel` and the lent reader.

## B. i9 fresh-buffer test (`bench-direct-prefault-r2-i9`)

Two arms of one binary, both the public `decode_parallel`; the only difference is whether a
finish job first asks for its block's pages in one request.

Prediction: call time 0.97 on Wikidata x4 (0.94-1.00) and 0.97 on distinct blocks. A bare-metal
fault costs less than a VM's, so the VM ratio is an upper bound on the gain. Peak RSS unchanged
within 1%. Text and random within 0.98-1.03. The rule is in README.md.

## Re-pin, 22 December 2026, before any i9 data

The i9 recipe's source moves from `7dd82f53` to `f90814c81981a79478f63ddde203ea283016a7bf`, the
0.5.35 release candidate. The only `src/` change between them (#3873) sets the stream decoder's
workers at exactly 10 unpinned threads. The direct route, which both arms use, is untouched, so
part B's prediction stands. Part A's results stay at `7dd82f53`.

## C. Different files in sequence (VM), written before any sequence run

Six different pieces of the distinct Wikidata corpus, 250 to 700 MB decoded, each decoded once in
one process, at `f90814c8`. Arms: `fresh`; `into`, the proposed function used as documented (keep
the first output, decode into it, and on a refusal decode fresh and keep that); `roomy`, the same
with a 1 GiB buffer from the start. Orders: mixed (400, 250, 700, 300, 550, 470), largest first,
smallest first. Six paired rounds, default and aligned builds. Total is every call plus every free.

| order | `into` total / fresh | `roomy` total / fresh |
|---|--:|--:|
| largest first | 0.84 | 0.86 |
| mixed | 0.98 | 0.86 |
| smallest first | 1.45 | 0.86 |

First call: `into` and `fresh` equal; `roomy` within 2%. A file that does not fit is decoded up to
the buffer's end, thrown away and decoded again, so `into` should lose badly when files grow.

**Rule.** The slice-only function is good enough to propose alone only if `into` is no slower than
`fresh` in total, beyond noise, in all three orders and both builds. If it is slower in any, the API
needs a way to size or grow the buffer without decoding twice, and that is tested before a choice.

## Outcome of part B, added after the i9 run

Wrong. Call time was 1.0373 [1.0181, 1.0568] on Wikidata x4 and 1.0289 [1.0143, 1.0438] on distinct
blocks, against 0.97 for both. Peak RSS (within 1%) and text and random (within 0.98-1.03) held.
Verdict SLOWER; `results/i9/verdict.txt`.
