# Which predicate beats alternating deletion?

24 December 2026, integration readback of `45291878d`. Frozen inputs,
tests, timings and constructor STOP preserved. These corrections
supersede conflicting interpretation in the earlier notes. No retiming.

## Decision

The strict three-hop alphabet rule removes **42.418%** on the 116
held blocks, below the independent alternating optimum of 43.337%.
The packed implementation removes **45.175%**. It changes one test at
the incoming nonliteral boundary, which reverses the comparison on
every panel. The saving for this extra rule alone is worth just
0.059 to 0.100 ns per original held row under the fresh model.
Construction of the full packed product still exceeds its allowance.

| Identical panel | m | Strict K=3 | Packed K=3 | Extra deletions | Alternating optimum | 8m′ / 6m | 8m′ / 4m |
|---|---:|---:|---:|---:|---:|---:|---:|
| Train 117 | 13,042,101 | 42.691% | 45.293% | 339,342 | 43.577% | 0.7294 | 1.0941 |
| Held 116 | 13,525,480 | 42.418% | 45.175% | 372,993 | 43.337% | 0.7310 | 1.0965 |
| c00 first 100 | 21,804,097 | 41.163% | 44.502% | 728,058 | 41.774% | 0.7400 | 1.1100 |
| c00 first 150 | 31,781,798 | 41.253% | 44.554% | 1,049,151 | 41.873% | 0.7393 | 1.1089 |
| c07 first 100 | 20,709,531 | 41.972% | 45.252% | 679,358 | 42.493% | 0.7300 | 1.0950 |
| c07 first 150 | 31,194,250 | 41.926% | 45.223% | 1,028,572 | 42.439% | 0.7304 | 1.0955 |

The 100-block prefixes reproduce `bench_dag`. The 150-block panels
reproduce `main.rs` and include the prefixes. Distinct refers to
two Open-shaped slices, with no claim of production eligibility.
The first 117 and last 116 use the original Wikidata Open mask.
Only the marked row is pinned by this research constructor. The
alternating optimum is Σ⌈length/2⌉ over the runs of eligible
non-marked literal rows along the full cycle. This is an upper
bound only for nonadjacent deletions. The [rows](matched.txt) check
each source state and the initial marked traversal. The ratios
use actual compacted counts, with 6m representing 4-byte links
plus 2-byte codes. Even compacted, the 8-byte links alone use
more space than the original link array. The unremapped version
uses 8m plus metadata.

## Calculation

Write u → v for the original forward return step and a(v) for
the last-column byte at v, equal to the last byte emitted by u.
Let b(v) be the first byte emitted by v. A candidate v must be
an unprotected literal whose current suffix depth d(v) is below
3. Both rules can take v whenever ρ(a(v)) < ρ(b(v)). Separate
the successful joins into L with a literal predecessor and N
with a nonliteral predecessor. The packed rule finalises all
literal suffixes first. A nonliteral predecessor is a guaranteed
survivor, so it may take **any** ready v. Let X be these additional
joins with ρ(a(v)) ≥ ρ(b(v)).

```text
m′strict = m − L − N                  m′packed = m′strict − X
d(u) = 1 + d(v) on a take, 0 on a miss
```

These formulas use the same ρ for both arms. The spelling data of
a literal v are already final when a nonliteral u extends its own
word. Since u cannot be taken, all literal decisions are unchanged.
No two predecessors can take v. X credits one extra deletion per
join even if the suffix it acquires has several letters. For held
blocks L = 4,852,076, N = 885,120 and X = 372,993. The earlier
shorthand “no NL” for the 42.42% census was inaccurate. It already
includes N. Literal-only eligibility `dag_lit` is more restrictive
and also uses a different frozen order.

The earliest nonliteral in a path provides a simple potential for
the extension. Give v level zero if LF(v) ∉ S, and 1 + ρ(a(v))
otherwise. A deleted v has Ψ(v) ∈ S, hence LF(Ψ(v)) = v ∈ S.
Its successor's level is 1 + ρ(b(v)), strictly larger in either
case. Every cycle retains a row even after this relaxation. Capping
chains or protecting extra anchors only reduces the deletion set.
With L = (1,0,0), S = {0,1}, mark 1 and identity ranking, the strict
rule keeps both rows. The packed rule takes row 0, attaching byte
0 to the marked word (0,1). Both emit (0,1,0).

The [Lean module](AlphabetDagElim.lean) proves the two potential
bounds and cycle results, the order equivalence on identical
label histories, the theorem for **actual** equal `returnWord`
lists and the LF-iterate comparison. The [small oracle](after.py)
checks both first returns from every surviving start on 227,214
cases. They differ on 49,460. The [untimed Rust test](audit.rs)
traverses the marked cycle in reverse order to resolve suffixes
independently of the code's descending alphabet order. It checks
every packed link, code and suffix byte, the exact output and hop
count, and counts X. The benchmark input builder assumes a
full cycle. The proof and tiny checks also cover disconnected
cycles. This verifies an algebra and a research probe, with no
claim of a malformed-input-qualified implementation.

On held blocks the N+X joins append 1,906,608 bytes to nonliteral
commands. The packed representation still executes its original
word and a separate suffix copy. Materialising concatenated words
instead would move 41,086 of those occurrences across length 16
before edits. Neither count is billed here as a measured LONG event.

## Common fresh price check

[after.py](after.py) uses the [0.5.35 direct prices and sensitivities](../../composition-probes/fenced-prefix-links/cost.py)
from the subsequent charged study. Original local timing data remain
in the `results-*.txt` files. The historic 1.93 ns credit and
0.294 ns comparator were the original screen. For the current
decision use 0.383914 ns per physical wired row and an optimistic
3.637913 ns per logical visit saved, with 2.536947 and 2.145781
as spell sensitivities. Hold all other counts fixed. On ×4
106,270,324 nominal visits become 58,200,756. Reserve 0.476422
ns per original row to clear 3%, leaving the entire new work an
allowance of 1.169126 / 0.671123 / 0.494185 ns per physical row.

On the held cut the optimistic ceiling is 1.167020. Transfer each
observed ratio only against its own comparator. W4/W0 requires
1.486183 incremental ns per physical row and W5/W0 2.178069.
Even A1/A0 needs 1.342935 without compaction, before charging the
new sink. A3/A0 reaches 4.041535 with compaction. See the [readback](after.txt).
The old minima from the VM give only screening evidence. They
suffice to retain the STOP under the same nominal pricing rule.
No new i9 inference from absolute local timings.

## Replay

From this directory, with the original corpus cache in `DAG_PANEL`
(an absolute path, see [README](README.md)), run

```sh
python3 -B verify_theorems.py
python3 -B after.py | cmp - after.txt
cargo +1.99.1 test --locked --release --bin bench_dag -- audit::matched_rows --ignored --nocapture > /tmp/dag-output
grep '^DAG ' /tmp/dag-output | cmp - matched.txt
(cd ../../lean-bwt && lake build LeanBwt.LiteralMonotone &&
  lake env lean -DwarningAsError=true ../permutation-product-probes/alphabet-dag-literal-contraction/AlphabetDagElim.lean)
```

I also replayed the original untimed 533-block census into a
separate working directory. Its 175 stdout lines beginning with
`Loaded Wikidata` and the frozen order both matched byte for byte.
The order's SHA-256 is
`78aedbdfeffaa3eeb94354acbe1ac92ebac06de8d94294da76b76aad76df1892`.
