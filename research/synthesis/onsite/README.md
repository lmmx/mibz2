# On demand, inside the paid decoder

12 December 2026 · [Problem](PLAN.md) · [Construction and proof](INVARIANT.md)
· [Reference tour](../replication/README.md)

**Yes to eliminating explicit spelling, no to an elapsed win over the
stronger control.** In the original induction a product can now be
acquired as a pair of names only. No partial spelling, length, hash
or expression traversal at acquisition. One exact implementation
uses the output itself as the only store of completed words. It uses
marked order from the faster tour, pays the ordinary RLE1 stage and
pays CRCs and delivery. The expensive operation left in this version
is the first demand. It must evaluate **all** 1,647,746 internal
products on the pinned large blocks.

## Whole decoder, paid x4

[Same protocol](../replication/parallel.py) and generic flags as
the tour test. [Raw](parallel.csv), [times](parallel.txt), [paired
ratios](ratios.txt). Medians of within-round ratios. Direct borrow
copies prior completed intervals. Short additionally caches short
roots inside 16-byte slots upon first use. The tour is the original
eager spelling and dictionary with segmented order. Same VM, separate
process for each run. Open here is the unchanged pooled release of
the archived source. No i9 reading.

| Workers | Tour / Open | Borrow / Open | Short / Open | Borrow / tour | Faster | Short / tour | Faster |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | .9052 | .9677 | .9387 | 1.0540 | 3/16 | 1.0213 | 6/16 |
| 1 | .9505 | 1.0227 | 1.0312 | 1.1042 | 1/8 | 1.0664 | 2/8 |
| 9 | .9257 | .9803 | .9724 | 1.0614 | 1/8 | 1.0374 | 1/8 |

Noisy. The three-worker borrow / tour range was 0.535–1.512.
For inclusive child CPU the corresponding median was 1.065.
In this session 1- and 9-worker cells also favoured the tour. There
is no support here for a wall improvement from on-demand products.

[Certificates](cert.txt) with each release decoder verify x1 against
libbzip2 and x4 against every byte and every block length at 1, 3 and
9 workers, no pool fallback. [Additional comparisons](altered.txt)
on 37 generated files, concatenation and 225 altered files include
222 error displays. These are local tests only.

## What was actually removed?

Callgrind 3.24 on these release binaries for one copy through the
three-worker byte comparison driver. The comparison itself is
external. The driver copies the decoded bytes and writes them out.
Inclusive instruction references in millions. Functions may be
inlined differently. Columns are nested and do not add.

| Arm | Driver | Inverse | First pass | Induction | Order + writing |
|---|---:|---:|---:|---:|---:|
| [Tour](tour.ir) | 3893 | 2439 | 505 | 678 | 1017 |
| [Borrow](borrow.ir) | 3605 | 2152 | 505 | 477 | 919 |
| [Short](short.ir) | 3898 | 2444 | 505 | 490 | 1208 |

It is possible to remove substantial work even **including** use.
Ir still favours the slower borrow. Data dependencies, prediction,
code layout and the active set can all affect this comparison.
This does not isolate a cause. The conservation identity in the
proof makes further changes of demand order unappealing by
themselves. With fixed product incidence the same closed products
are needed and the same number of bytes are copied. A quite different
option is to let the geometry tell us exactly when a product must
be copied and when we may consume it without leaving a declaration.

## Recheck

Use rustc 1.99.1. With absolute paths w for scratch, data for
[fixtures](../diagonal/replay.sh), and control for the archive of
[the generic replication](../replication/build.sh), run here.

~~~sh
bash build.sh "$w"
python3 audit.py "$w" "$data" > "$w/charges.csv"
bash run.sh "$w" "$data" "$control"
python3 stats.py parallel.csv
bash profile.sh "$w" "$data"
~~~

Worker-local capacities in the last columns of charges.csv can vary.
The profiling script needs Callgrind and working system debug symbols.
No production source in the checkout is patched.
