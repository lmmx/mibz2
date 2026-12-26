# Projection contract · X72 and C71

[Prospective gate](round7.md) at 65dc5a90c. Paid producer
edits [gaps.py](gaps.py), [X72](x72.rs) and [C71](c71.rs)
at 2bfaf207d, applied to the private F03 export only.
No production or unsafe code edits. The early C71 type
check caught a macro referring to the full mutable arena.
Split the guide from the prefix **before** binding that
macro. The X72 export was checked byte for byte after
the generator change.

## What is deleted

Every original S has a positive occurrence on each
axis. A positive G on A has its other occurrence on
negative B, and a positive I on B has its other
occurrence on negative A. At a coordinate belonging
to both G and I, the positive occurrences are empty
words. They connect one negative rank to another,
without a tape write and without any path to a nonempty
word at that coordinate. An ordered comparison can
establish their connection at birth.

For each certified overlap, the right-to-left induction
would first eliminate every position strictly greater
than that overlap's end. Any surviving part over the
overlap is unchanged. In fact, each step above it uses
the lesser of two widths. If a step touches a gap which
also contains a lower common interval, the operand on
the **other** axis cannot cross that lower interval's
boundary unless it also belongs to that same empty
pair. A positive nonempty operand cannot do so. The
higher steps therefore retain their spans when the lower
interval is removed. Equality instead of strict width
can change a surviving id and the branches taken.
The ordered remainder's intervals and words still
agree after restricting both axes. At a certified
common end the empty-empty step itself is skipped.
For equal starts, at least one side runs out on that
step. For equal ends consume their shared suffix.
The other side, if present, retains its remaining
positive interval. This gives the same projected
nonempty contacts and their original widths in order.
A raw alias or disconnected cycle elsewhere stays in
the original induction. The retained origin and raw
coverage checks still apply, including original failure.

Both negative occurrences of C are terminal already.
Joining consecutive Cs is legal only if **both**
orders are uninterrupted. Joining across an intervening
positive S is allowed. Its future effects occur within
the existing positive or one-sided endpoints, never
inside a completed negative-negative connection.
Splitting by final byte at seal is mandatory. Unbroken
parts of a merged Band still have the same code and
the same translation. No extra word, change to LONG
interning, new dictionary number, or different retained
rank is permitted. No later merge of completed Bands.

## Two realizations

- **X72** keeps only S during L formation. The previous
  L ordinal supplies the insertion point on A. Three
  words per possible G are held at the high end of the
  original grant. If q G have been consumed, at most
  2s+2+q cells including the sentinel have been installed,
  while the next descriptor starts at word 9(s+1)+3q.
  The former occupies at most that many words, since
  q ≤ s+1. The current G is read before its own space
  can be used. P53 proves the advance bound and unique
  G insertion. Four provisional heads use sentinel words
  0 (positive A), 1 (negative B), 2 (negative A), 3
  (positive B). The last two words are zeroed at closure.
  The first A insertion can use ordinal zero. The last
  can use the current sentinel as successor. Both full
  lists become negative followed by positive. No hole
  inside the live prefix.
- **C71** keeps every original G slot. The last 2(s+1)
  initialized words can be used during L. Before F check
  for every future I and the sentinel. An internal G
  has id strictly between 1 and the last domain id,
  with a strip on either side. Increase the left strip's
  high half and decrease the right strip's low half.
  Their other halves might already have changed. The
  candidate pointer is monotone, starts at 1, increases
  by one after a hit, has a poisoned final entry and
  saturates on a miss. Adjacent successful tests use
  consecutive positive gaps on both sides. When a run
  closes, read the **current** B predecessor and successor.
  Since the first gap cannot match, the provisional tail
  has been patched before any possible splice. No outer
  G can match, including the last G. Skipped G slots are
  unreachable on both lists. Even their stale halves
  name only in-range cells. All I and common nodes use
  one contiguous prefix in front of the remaining domain
  list. A first failure after a run is handled once.

Both call the old consumer with remaining raw rows
reduced by precisely the common mass. Original widths
are retained for the spiral decision. Either an
over-wide original occurrence or a merged C above
the certificate causes fresh F03 formation over the
same original inputs. C71 also uses F03 on short guides
and inadequate prefix room. Only initialized storage
is used. An unsuccessful attempt touched only scratch
and retained starts, all overwritten before reuse.

## Independent checks in separate test builds

[Builder](gaps_shadow.py), [dense row oracle](gaps_checks.rs),
[additional cases](gaps_tests.rs), [result reader](gaps_results.py).
The control is the original retained builder with Q3,
on a copy with poisoned scratch of the same initialized
length. Traverse both lists and check all halves, words,
reciprocal links, masses and the same live set. Recover
each terminal's original raw coordinate, verify equality
on **every** row of each C and remove it in a dense
prefix. Compare every remaining gap row and every strip
coordinate, width and atom after that projection.
Check the entire queue and tape buffer, original or
refined literal boundaries, all nonliteral Bands,
dictionary identifiers, links, original AA discovery
on old Bands and pre-sort edit multiset on each route.
This is an oracle in the same investigation. It does
not count as the required external review.

## Generated controls

All eight additional tests passed in both layouts of both
exports before their respective training simulation.
[Separate test code](gaps_tests.rs) repeats each call with
the dirty arena, compares to the full rank build and checks
every fallback slot. Of 17,334 tiny orders with 1–3 strips,
X72 found a nonempty projection on 12,744, with no recovery.
C71 found 402, with 10,482 recoveries. These include cases
with no room for the selective guide. Also tested over-wide
individual S, G, I and joined common cells, no strips, final
successes and the last narrow size of 21,844 strips. The
large dirty and minimum-grant checks agreed. For each export
the additional 5,411 synthetic columns gave 4,161 builds and
201,805 edit hits checked. 72 boundary cases and the same
225 active slice checks as F03 (206 built, 73 projected and
133 RLE scan recoveries) passed.
