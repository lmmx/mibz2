# Same-phase LONG folding, before measuring

Claim `decoder-composition--long-phase-fold`. Source b48edda38aa1e0ad51d221862831153ac2708dcf,
shipped default Open/BM8, Program capture then fresh direct output, ten threads.
Question: can the speller use the destination offset already in hand to select
a reusable four-lane CRC summary and a fixed-size interior copy, without
breaking the vector loop around every short gap?

* #3979 (eaa10a73) declined high expansion. Keep every capture condition,
  especially 0 < final length <= 2 n. #3919 (5d5a7473) priced only patched
  rows. Exclude every dictionary suffix edit and keep interval_rle intact.
* Unlike word-crc-affine and code-keyed-rle1-crc-census, stay in the four
  unreduced lanes throughout each tile and pay no scalar joins at hits.
  R1 (20 December astra-codesign) certified clean RLE1 groups and folded
  every byte, with expensive visit marks. R4 carried table tails. Neither
  established reuse of identical aligned group slices at actual Program
  tile offsets. Retain those marker and finalisation costs here.

Freeze both partitions before the census. Take #3919's exact benchmark
fixture (16c9871f…0cc250d), first 117 Open blocks as development, last
116 as unseen, no selection or refitting. Four independent copies of x1,
no shared state between blocks. Use the actual ordered pages, check a dense
inverse and stateful RLE1 against the edited output and shipped finish,
including stored CRC. Reject truncated quartets. A refusal always uses the
original fallback. No root changes or altered stream checks. Count visits,
lengths, entry states, edits, gaps between unedited LONGs, page/tile cuts,
the true final fold in each tile and all head/tail fragments.

Key = (original code, byte offset in tile modulo 64). Use the maximal run
of whole 64-byte groups inside that word, skipping a tile's initial seed
group. Require at least two such groups, because the replacement itself
costs one fold. For a word starting at tile offset zero exclude it if the
initial seed would change its summary. The first eligible visit builds a
summary, subsequent equal keys can hit. Include a more generous bound
that ignores the seed exception. Do not filter by incoming RLE1 state
once the unedited code is certified. Observe how much an exact entry-state
key would lose. Check jumps with a safe polynomial oracle, including
asymmetric lanes, arbitrary register inputs and tails, before reporting
a positive opportunity.

Use research/cost-map/plan.py release 0.5.35, 10t_direct, fresh call.
First give each repeat free spelling (LONG coefficient and per-row share)
and all of its interior CRC, without reducing first touch. Report also CRC
alone. Use observed counts scaled by output to x4, no other stage savings.
STOP for <1% whole-call optimistic room on unseen, or <1% after charging
all replacement costs. Include the planner overlap correction for the
combined case and show unattenuated figures too. The estimate is conditional
on those prices, never a speed result. Charge streaming output, tag and
marker traffic, misses and setup, summary construction, finalisation, peak
storage and lookup; report unpriced terms as counts or break-even budgets.
No native kernel until the ceiling earns one. An eligible result would
need exact paid fresh-call paired validation, guard and error parity under
a separate pre-timing freeze. Invalid results stay invalid until fixed.
Budget 55 elapsed minutes from hold, <=15 CPU minutes of probes, one
diagnostic correction, no i9, no new unsafe, no production edits.
