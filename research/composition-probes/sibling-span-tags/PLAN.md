# Sibling span tags: plan, frozen before any count or timing

Investigation `decoder-composition--sibling-span-tags`. Research only: no `src/`, queue or release change.

## Question

Open's tour visits every retained rank once. Ranks x and x + d (d != 0) are **lockstep** at a visit when every
rank between them has the visited rank's word and consecutive links. Two strands that stay lockstep for k visits
spell the same text, and the second resumes at the first one's rank plus d. #4010 (twin copies, STOP) found this
worth 28.17 ms on `10t_direct` by its frozen scheme, but the bookkeeping it used at every chased visit (rank log,
rank-to-visit scatter, two neighbour probes) cost 3.21 times the plain chase.

This asks whether the tour can **construct** the copies online with bookkeeping that stays in registers:

- **Wiring** adds two 4-bit fields to each link: `left[x]`, `right[x]`, how many consecutive ranks below and above
  x are lockstep with it at x (same word, consecutive links), capped at 15. Lane anchors and the primary break
  spans, so no copy crosses a lane boundary.
- **Each lane** carries one recording: its start rank x0, its start position in the lane's output, and an offset
  interval [-lo, hi]. At each visit the interval is intersected with the visited rank's span. A sibling offset d
  that leaves at visit j, j >= 2, gets a record (source position, k = j visits, exit rank x_j + d), and its rank
  x0 + d gets a tag. When only d = 0 remains, a new recording starts at the current visit.
- A lane that reaches a tagged rank copies the record's bytes and resumes at its exit rank.

No rank log, no scatter per visit, no probe of a neighbour's link. The new work at a chased visit is two field
extracts, two minima and one predictable branch; records are written only when siblings leave.

## Relationship to stopped work

Same opportunity as #4010's twin copies (lockstep strands), different construction: what #4010 priced and stopped
was the per-visit bookkeeping, and that is what changes here. Sibling offsets up to 15 either side are covered, not
only x - 1 and x + 1. No dictionary word is added (iterated Open's free-constructor walk lost by overflowing L2
with new words; copies come from the lane's own output).

## Census (exploratory, feeds the price)

`src/bin/census.rs` on the 233 Open Wikidata blocks (`research/cost-map/results/block-costs.tsv`, pinned corpus),
strips and retained ranks as in #4010's census, codes from a deduplicated dictionary:

- **lanes:** the shipped twelve-lane round robin, anchors m/12 apart from the root, copies taken when reached;
- **text:** one lane in text order, for comparison with #4010's twins.

Counted: link reads (chased visits plus one per copy), spelled visits, copies, copied bytes, records written.
Every lane's code sequence must equal the plain chase's; every copy is checked against the text.

## Screen, frozen here

Paired and rotated on this VM, one worker, all 233 blocks, 10 timed rounds after one warm-up, the harness of
`twinscreen.rs` (#4010):

- **plain:** #4010's plain twelve-lane chase, unchanged;
- **tags:** plain, plus span fields computed in the timed call (wiring), the interval update at every step,
  records and sibling tag stores when siblings leave, and a test of the tag bit on every link. No copies are
  taken, so it does at least the work of a tag chase at every chased visit.

**Rule.** With f the census's chased fraction (link reads / m) on twelve lanes and S its saving on `10t_direct`
under #4010's frozen copy pricing (`holes.py`, `copies()`), and the bar 10.58 ms:

- projected added cost = (tags / plain - 1) x 42.64 ms x f;
- **STOP** if the projected added cost is at least S - 10.58 ms (or S <= 10.58);
- otherwise **CONTINUE**: build the copy kernel and run #4010's part-2 screen (CONTINUE at most 0.90 of plain
  chase + spell on both the primary and a held-out set, STOP above 0.97 after one rescue).

Instructions and simulated mispredictions (callgrind, 14 blocks) are reported beside time.

## Lean

`Lockstep.lean`: for any link and word functions on ranks, if offset d lies in the span at each of the first k
visits from x0, then the k-step words from x0 and x0 + d agree and the k-th rank from x0 + d is the k-th rank from
x0 plus d. This is the invariant every record relies on. It does not prove the Rust.

## Budget

One session: census, Lean, screen, and the copy kernel only if the screen continues.
