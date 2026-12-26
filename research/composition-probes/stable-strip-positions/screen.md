# Paid comparison protocol

Applies to Round 1 on the P0 control, prospective. All wall deltas in
the paper ledger refer to the ten-thread fresh Wikidata ×4 API.
No performance measurements on a cloud machine. The independent
hardware decision belongs to one reviewed i9 registration, if earned.
This local screen checks exactness and compares deterministic guest
work in the pinned builds. A lower instruction count is never by itself
a wall-time result.

## Data, correctness and finite budget

1. Use disposable release builds from `build.py`, Rust 1.99.1 D/J,
   normal default features. Diagnostic outlines partition the work.
   Keep the tests and outline exports separate from whole. No PGO,
   CPU-model tuning, stored index or new unsafe code. Old fallback,
   original input and worker calls remain live. Record generated
   symbols and check specialisations, output and route before any
   performance conclusion. Mechanical harness errors invalidate only
   affected cells. Record any repair before measuring that cell.
2. Development uses the first 217 file blocks (117 captures). Validate
   against the independent decoder bytes, raw RLE length, all block
   CRCs and the control route. Validate the complete 431, including the
   remaining 214, and the complete 12 MiB c06 window from P0. Require
   equality of every output, every Program decision and all block
   boundaries. Use ×1 and ×4 whole calls with ten requested threads
   and the fixed test machine. Check both layouts. A genuine candidate
   mismatch is a failure of the implementation. Keep counterexamples,
   distinguish a correctness repair from a new performance test.
3. Run deterministic malformed input differentials in D/J against their
   corresponding control. Cover truncations, mutation of block and
   combined CRC, invalid and legal changed primary, table/payload bit
   flips, bad magic, padding and concatenation on real and synthetic
   blocks. Require all error kinds, bits and block numbers to agree,
   compare successful bytes in full. At least 1,000 mutations per layout
   and arm. Exercise stock library tests plus specific unit or property
   tests for the changed contract. Any new or changed unsafe path would
   require B5, including independent review, and is outside this screen.
4. Per arm and layout take one training profile, one held-out profile
   and one distinct check at most per declared boundary. For whole
   worker checks use a second build with plan/finish boundaries alone.
   The training forecasts decide how to interpret the held evidence.
   Freeze algorithm, code layout, test and forecast **before** those
   comparisons. No JCC placement search, selective block exclusions,
   profile averaging or retry to improve a verdict. Allow up to three
   hours per arm for the experiment. Unspent time goes to investigating
   what still gets rebuilt. Discovery, installation, tests and hardware
   review are separate from performance runs.
5. Score both D and J. Compare actual Valgrind Callgrind 3.24 guest
   work (32 KiB I1/D1, 256 KiB second level, 8-way, 64 B). Use
   `U = Ir/4 + 14*(Bcm+Bim) + (D1mr+D1mw) + 4*(DLmr+DLmw) + 8*I1mr`
   as a predeclared weighted count. This combines issue, branch and
   locality stress heuristically. It does **not** estimate CPU cycles.
   Show components. Sensitivity uses issue only and twice the miss
   terms. For a deleted REP strip copy include a correction adding back
   its bulk activity in the primary score (per 12×S bytes grant only
   the 0.022 ns/B hot price in the paper model). State the exact
   correction before the affected comparison. For arms with the
   same copy the same terms cancel.
6. A workstation prospect needs lower U in **both** training layouts
   at the affected inclusive boundary, and positive margin at the
   full worker in both held layouts, with no critical correctness or
   resource objection. Require the smaller paid held-worker U saving
   to exceed 0.15%, about 0.19 ms on the reference if all transferred.
   Check wider movement including unmodified calls. A miss on a point
   forecast does not reset the cutoff. Report mixed indicators. Price
   the whole ×4 API again before any workstation request. Number of
   probes and tests cannot make an unreviewed pin eligible.

## First build, W1

No materialised AA sighting list for the direct Program. Make the
existing plain wire loop consume the same packed Bands and queues.
Only if the RLE1 J3 interval is nonempty, binary-search those wired
band slices by their last retained rank and emit the same range
hits. Use their existing byte cursors. Keep suffix, interior, code,
hit, guard and edit rules. No search on a per-row reconstructed key.
A missing AA filter can add J2/J3 probes. The paid training boundary
is wiring plus edit **including** any movement in construct setup,
capture and chase, i.e. the full P0 middle. Check the isolated
wire+edit subtotal too. A training win requires both to improve.

| W1 prospective | D | J |
|---|---:|---:|
| wire Ir / stock | 0.70–0.88 | 0.70–0.88 |
| edit Ir / stock | 1.12–1.45 | 1.12–1.45 |
| wire+edit U / stock | 0.81–0.95 | 0.81–0.95 |
| full middle U / stock | 0.980–0.997 | 0.980–0.997 |
| held full worker U / stock | 0.989–0.998 | 0.989–0.998 |
| paper ×4 API ratio at 125.757 ms | 0.9955 | 0.9955 |

Expect 232 direct acceptances, block 270 unchanged and no differential
output errors. No increase in live temporary storage. Miss on a
range is reported even if the gate passes. If it fails, distinguish
raw queue cost from the cost of finding J2/J3 or the vector filler.
