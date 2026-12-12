# Searching an ordered return grammar after forgetting the column

## What changed

An ordered return grammar lets us compile RLE1 into the words **after** discarding the last column, the run records and any full-column index. Each count becomes a substitution on one occurrence of a word. All subsequent grouping, cutting and concatenation operates on final bytes. It can use ordinary lengths, ordinary concatenation and ordinary CRC composition. There are no RLE1 entry states, even for a phrase containing only the empty result.

The [earlier quartet search](../../composition-probes/count-candidate-route/README.md) can exploit a dense Ψ table when one exists. The [code reuse census](../../composition-probes/code-keyed-rle1-crc-census/INVESTIGATION.md) studies how often an entry agrees with a context-free expansion. Here the observation is different from both. We use the ordering of **destinations of an entire family of words** to find exactly the missing contexts away from the traversal. This also answers how to use a column observation despite the [late histogram obstruction](https://github.com/lmmx/mibz2/commit/3ab0e0fc4). An already paid sparse grammar can be sufficient even when it does not answer a general last-column query at constant cost.

The native prototype uses the normal Open constructor. The construction below works for arbitrary sections, including ones with no relation to widths. This is a change in the evaluation problem. The physical result is close to the local control and gives no evidence that this change alone can close the 68.04 ms gap.

## Interface and derivation

Let P be stable inverse LF. Choose retained rows R in increasing physical order. The induced edge out of j in R has destination T(j), the next retained row, and nonempty word w(j) of encoded letters F from j up to that return, excluding the destination. This definition works on every cycle meeting R. Additional cycles can go unobserved.

At each letter a, list the sources j of words ending in a in **increasing T(j)**. Each band in this list has consecutive j and a common code. The lists are cheap in the existing representation. A word ending in a took its last step into a retained occurrence of a in L. The wiring reads that occurrence queue in order, band by band. The source rank starts at b.dst() and the number of occurrences is the difference of successive b.end() values. Thus the code, the ordered bands, the ordinary final links and 256 band cursors suffice. A section chosen by another method would have to pay for an equivalent ordering or its substitute.

**Order lemma.** For every d, the first d encoded characters starting at retained ranks are lexicographically nondecreasing in those ranks. For d=1 this is F. At equal first letters P preserves strict row order by stability, so induction proves the claim. Ties are harmless, even on arbitrary columns. The first d letters after a word in an a-list are therefore nondecreasing along that list. A comparison may use up to d nonempty successor words, irrespective of their lengths.

**First seam lemma.** Every occurrence of a⁴ either lies entirely inside a word or has a unique first seam after s of its letters, for s in {1,2,3}. In the latter case the word ends with at least s copies of a and the continuation begins with a^(4−s). Conversely those two conditions give an occurrence starting exactly s positions before that seam. If several s qualify they refer to distinct starts and must all be reported. Later seams have no role in deciding ownership. In particular a word of one byte can start a token spanning four or five words.

For s=1 the suffix condition is automatic in its a-list. Binary-search the *last* continuation in each band to locate the first possible band. Search within that band and report the equality interval, continuing across bands as necessary. For s=2 or 3 the code tells us if the suffix condition holds. Search only qualifying bands. For the contained case, scan each distinct dictionary slot once and expand each quartet offset over the word's occurrences in its bands. The native witness scans the slots as given, including any duplicate slots. It does not reconstruct the n-byte column or visit every occurrence to discover starts.

Generalization. The same method works for any fixed nonempty pattern, replacing a suffix test by equality with the appropriate prefix of the pattern, and the comparison string by its remaining suffix. For one letter before the first seam the list still gives the entire first test. For longer splits the final letter fixes which ordered list to query. No closure under arbitrary word alphabets is required. The ordering refers to the **original encoded letters**, so queries must finish before changing words.

## Finite meaning and safety

Keep coordinates (retained rank, offset in its original word). Successor increments the offset or follows the link and resets it. Sort the sparse starts, dropping quartets that enter the marked row at positions 2 through 4. Connect each to the earliest later start within the next four positions, stopping before the mark. Greedily take starts along each such chain with spacing at least five. An accepted candidate whose fifth position is the mark signals an unfinished terminal token and causes a reference replay. See [DIAGONAL.md](DIAGONAL.md) for the proof. The implementation also declines closed conflict components and excess hits.

At an accepted count position x substitute a repeated F[x] times for the count octet. Sort by (rank,offset) and build at most one replacement word per touched rank. This makes the empty label at a zero count legal and preserves its link. The next index needs the encoded word for discovery only. For evaluation its new spelling is already final. The exact length is n + Σ(count−1).

Two separate checks are essential. The sum of encoded lengths of all return edges must be n. In this constructor this is retained + thick_area. It excludes invisible cycles. The bounded lane walk must take exactly the retained number of steps, include all 16 segments on the marked cycle, close there and produce the predicted length. Both checks take place before returning the block. The second excludes visible off-cycle components. If either fails, fall back to the archived decoder, which handles arbitrary cycles, repeated or truncated. The CRC of the actual output remains mandatory. The 2,048-hit cap, added-spelling and length caps of 1,280,000, tag bit, small-block threshold and other guards are research choices. They cause ordinary paid fallback. The prototype copies a lane body into the scratch build to give it a refusal return. No production source file is edited in the worktree.

## What failed on the way

1. [Lift](transport.rs) queried the split store successfully, then followed the count backwards through thick strips to the nearest word start. It stopped at 8,192 attempts on 51 large blocks. The independent [depth census](seam.csv) gives 1,501,932 backward probes without a cap. A compressed word may be cheap to emit and expensive to enter from inside.
2. I incorrectly deduced from the count's distance to the preceding seam that all quartets were contained. The [closed version](closed.rs) tested this required condition and correctly **refused all 233 large blocks**. Closed.csv records this failure only. It includes diagnostic interference and measures a double attempt. The updated census records all four seam flags. A retained count gives no information about earlier seams.
3. Turning that test into a reporting operation gives the first seam construction. The entire count-routing path is now checked against all four flags by [reconcile.py](reconcile.py).

## Evidence

[Production-shaped probe](grammar.rs), [entry and guard](guard.rs), [audit by block](audit.csv), [times](seams.csv). Per one copy of the 233 large blocks:

| Observation | Total |
|---|---:|
| Original encoded bytes | 209,697,662 |
| Retained visits still required | 26,567,581 |
| Existing bands scanned | 827,858 |
| Nonliteral slot bytes scanned | 7,500,721 |
| Ordered comparisons | 240,017 |
| Successor words read by those comparisons | 326,563 |
| Bands with a repeated final letter | 13,370 |
| Quartets contained in a word | 8,184 |
| Of those, count at next word | 1,000 |
| Crossing quartets | 3,842 |
| Of those, a seam after each of four letters | 3,668 |
| Final decoded bytes | 209,691,304 |

The comparison counts exclude dictionary summation, band and edge accesses to locate the start of a comparison, sparse sort and successor work, cloning, placement and CRC. The timed arms pay all of these. The existing consumer still chases the retained rows. The research build also keeps a thread-local replacement kernel and pays the normal path on refusal. See [NATIVE.md](NATIVE.md) for experimental boundaries.

[Independent finite checker](proof.rs) and [output](proof.txt). For all binary columns through length 8 and ternary through 6, check every nonempty subset of retained rows. Build bands with a separate dense model. Compare all reported cyclic starts *before* filtering even on multiple cycles. On every full orbit use each retained mark and check complete bytes, length and terminal errors. Also include long overlapping chains and extremes 0 and 255. Combined, 144,032 sections, 202,340 starts, 91,444 full-lap marks, 83,210 successes and 8,234 unfinished cases. The little reader relaxes the lane minimum and uses the same substitution arithmetic. It checks 25,483 empty output word visits.

All 233 large blocks take the new path. All 431 match libbzip2. An untimed [full ×4 guard](certify.txt) through the exact release library verifies 1,724 delivered blocks, correct per-block sizes, all bytes and no fallback from the pool at 1, 3 and 9 workers. [Additional differential screening](robust.txt) uses 37 generated streams and their concatenation plus 225 altered inputs across all five binaries. That checks returned bytes or the displayed error. It is not an exhaustive adversarial integration proof.

Trial/control paired medians 0.9567, 1.0302 and 0.9859 at 1, 3 and 9 workers. The primary three-worker VM screen fails. No workstation result. The useful finding is an observation and substitution law, with a path into a real end-to-end decoder.

## Reproduce

After [replay.sh](replay.sh) with absolute scratch path /tmp/data and using rustc 1.99.1 from this directory:

```bash
rustc --edition=2021 -C opt-level=3 -C overflow-checks=true proof.rs -o /tmp/finite
/tmp/finite | diff proof.txt -
bash grammar.sh /tmp/grammar
python3 measure.py /tmp/grammar /tmp/data seams > /tmp/grammar/times.csv
python3 reconcile.py /tmp/grammar/seams.log | diff audit.csv -
bash certify.sh /tmp/grammar /tmp/data | diff certify.txt -
```

Use separate, fresh absolute scratch directories. The initial failed condition can be recreated with `bash grammar.sh /tmp/reject closed`. The earlier [lift script](lift.sh) produces the native positional experiment.
