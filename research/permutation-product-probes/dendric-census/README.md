# Dendric census of maximal repeats on held-out Wikidata blocks

Investigation `permutation-product-discovery--dendric-census` (6 December 2026). The question and
decision rule were frozen in the lease and in [registration.md](registration.md) (commit
`0cd7152e`) before any data was read.

## Verdict (frozen rule): **scoped dead end, but on a different mechanism than the rule assumed**

| quantity | value |
|---|---:|
| held-out blocks / bytes | 116 / 104,398,845 |
| Open retained rows `W` (the anchor: 13.53 M `openL16` visits) | **13,525,480** |
| maximal repeats (including the empty word, per block) | 3,264,267 |
| share of `W` under a **tree** (`b0 = 1`, `b1 = 0`) | **4.28%** |
| share of `W` under a non-tree graph | 95.72% |
| share of `W` under a far-from-tree graph (`b1 ≥ 2` or `b0 ≥ 3`) | 50.90% |
| unweighted share of maximal repeats that are trees | 7.73% |

The frozen rule needed at least 50% non-tree and at least 25% far from a tree. Both thresholds
are met, so the recorded verdict is **DEAD_END (scoped)**.

**Reading the verdict.** The rule took "far from trees" to mean that return-word vocabularies
blow up. The census shows the opposite deviation dominating. Cycles are rare. The non-tree mass
consists almost entirely of **forests**: graphs with several components and no cycle.

| shape of `W` | share |
|---|---:|
| `b0 ≥ 2` (disconnected) | 91.7% |
| … of which acyclic, `b1 = 0` (`b0` = 2, 3, 4, ≥ 5) | 43.6%, 15.6%, 10.0%, 16.2% |
| `b0 = 1`, `b1 ≥ 1` (connected with cycles) | 4.0% |
| `b1 ≥ 2` | 6.9% |

The bispecial multiplicity `μ = E − V + 1` splits the same work by sign:

| `μ` | share of `W` | |
|---|---:|---|
| `μ < 0` | **88.2%** | weak bispecials |
| `μ = 0` | 5.1% | neutral |
| `μ` from 1 to 4 | 2.7% | |
| `μ ≥ 5` | 4.0% | |
| `μ ≥ 50` | 1.9% | |

By the Balková–Pelantová–Steiner count, a context's number of return words is one plus the sum of
`μ` over its bispecial extensions. Weak bispecials *subtract* from it. So the expensive Open work
does not sit under the strong bispecials that would inflate derived vocabularies. Only about 6.7%
of `W` is under `μ > 0`. Most of it sits where the extension graph has split into separate
components. That is the signature of a finite, sparse text: at depth around 3, the bytes that
precede and follow a factor are seen in only a few combinations.

So the census does **not** kill return-word induction on vocabulary grounds. It shows that
dendricity (the tree condition) is the wrong regularity to look for in this data. The relevant
regime is weak and forest-like. There the derived alphabet at a context is *smaller* than `#A`,
and the cost question is routing, not vocabulary. That is Dot's question from the same review:
whether the next occurrence can be located more cheaply than walking to it.

## Where the work is (attributed to the deepest maximal repeat containing the row)

| `|m|` | tree rows | non-tree rows |
|---|---:|---:|
| 0 | 0 | 705 |
| 1 | 722 | 130,644 |
| 2 | 23,663 | 1,219,944 |
| 3 | 66,602 | **5,201,611** |
| 4 | 54,611 | 2,440,997 |
| 5–8 | 86,804 | 1,145,666 |
| 9–16 | 117,527 | 675,941 |
| 17–32 | 56,353 | 508,760 |
| 33–64 | 56,506 | 571,627 |
| > 64 | 115,974 | 1,050,823 |

55% of `W` attributes to maximal repeats of length 3 or 4. The `top_3gram` products work at that
depth.

## Exactness and reproduction

`cargo run --release -- wikidata.bz2` rebuilds the census from the corpus pinned in the
registration. The SHA-256 was checked at `82f65ace…`. The census:

- asserts that each held-out block's stable LF is one cycle;
- asserts that the text it spells equals `mibz2::bwt::walk`;
- asserts that every cyclic LCP is shorter than `n`.

`cargo run --release -- --selftest` compares the per-shape counts and attributed weights with
brute-force enumeration of every factor (2,909 primitive texts, thin-run limits 1–4).

Run environment: 2-vCPU Linux container, rustc 1.99.1. Wall time 25.4 s, CPU 25.3 s, peak RSS
455 MB (`data/run.meta`). The full output is in `data/census.txt`, which includes every
`(b0, b1)`, every `μ` and the per-block rows.

## Caveats

- This is a diagnostic only. There is no timing and no decoder change.
- No credit was removed for short-period repeats or affine-repeat absorption.
- Attribution to the deepest maximal repeat is one frozen choice. Shallower contexts reuse the
  same rows.
- Weight is visits, not emitted bytes.
- The census measures extension structure, which bounds vocabulary. It says nothing directly
  about routing cost.
