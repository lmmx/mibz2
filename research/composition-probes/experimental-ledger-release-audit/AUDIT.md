# Experimental ledger rows: release disposition audit

Investigation `decoder-composition--experimental-ledger-release-audit`, read on master
`c140488337` (6 December 2026). Question: for each of the 11 `frontier/ledger.tsv` rows in
state `experimental`, does frozen physical (i9) evidence qualify the change for `default`
under PERFORMANCE-POLICY §1–§2c, and if not, what exact handoff or retirement does it need?

Decision rule (frozen before reading the rows): a row moves to `default` only if its code
already runs on the default build **and** an adopted physical i9 bundle (C5/C6) supports it.
VM/CI CPU figures alone never qualify (§2c). Instruments marked "never on a production
path" are not candidates. No new measurement is spent here.

All 11 changes are ancestors of `v0.5.23` (they shipped in that release as opt-in
features, or as research instruments).

| PR | mechanism | default build? | physical evidence | disposition |
|---|---|---|---|---|
| 895 | ideal-parts oracles (C/M/R/D) | no, by design | none needed | stays `experimental`: research instrument. Cargo.toml says remove once the ideal-parts matrix is analysed |
| 1010 | mtf-fold | no (`mtf-fold`) | VM only: +1.6% wall; batch measure STOP | handoff → claim `mtf-fold-streaming-admission` |
| 1041 | scan-oracle | no, by design | none needed | stays `experimental`: research instrument for the mtf-fold kill tests |
| 1053 | A6b endpoint redesign | no (`a6b-endpoint-redesign`) | **i9 STOP**: −1.8% wall at 1T, +0.7% wall and +4.2 MiB at 8T (origin/evidence a6e427b1) | does not qualify. Handoff → #2592 (`a6b-overlay-dict-route-scoped-rescue`, held, head 71241b0b, C6 review done, admission waits on a claim slot; its i9 port is being supplied by workstation run 20261206T221850Z-786b57) |
| 1110 | four-lane forward walk | **yes, since #1775** | **i9 adopted**: origin/evidence 22f2d7d6, wikidata 0.8773x at 1T … 0.9132x at 12T, 10/11 C6 clauses, owner Option 1 | **moved to `default`** in the ledger |
| 1132 | L1-batched fold + OutQ16 guard zone | no (`mtf-fold`) | VM only; STOP at local gates | handoff → `mtf-fold-streaming-admission` |
| 1217 | per-lane slabs for the walk | **yes, since #1775** | as #1110 | **moved to `default`** |
| 1234 | 4-rank push_slow cap | no (`mtf-fold`) | VM only; STOP on text and runs guards | handoff → `mtf-fold-streaming-admission` |
| 1268 | Cargo.toml comments only | no runtime change | n/a | stays `experimental` (comment-only; its lanes note was superseded by #1775's) |
| 1312 | bounded ≤80 KiB walk arena | **yes, since #1775** (this is the exact code #1775 promoted) | as #1110 | **moved to `default`** |
| 1943 | construction oracle through the lanes | default part behaviour-identical; oracle research-only | none needed | stays `experimental`: research instrument |

## Ledger gaps found and filled

`ledger.py --missing --since v0.5.17` reported four merged default changes with no row:
#1343 (scanner three-symbol entries; i9 44e8cc57), #1594 (syms buffer kept across stream
end; local paired run), #1775 (the four-lane walk promotion; i9 22f2d7d6), #1783 (pinned
7T/9T trim; i9). Rows added from their merge messages' registered figures. `--missing`
only checked since the latest tag, so these predate-tag gaps went unseen.

## Handoff: mtf-fold (rows 1010, 1132, 1234)

`mtf-fold-streaming-admission` is `blocked` since 2 December only because the parked
integration hold `low-thread-open-unification` (#1940) shared `src/parallel.rs`. Read
now: that hold is `released = true` (expired 2026-12-02T22:55Z) and #1940 is closed
unmerged. The claim's own reopen condition is "hold released or #1940 terminal **and** an
open slot exists". The first half is met; the open-claim count is 12 against
`max_open_claims = 12`, so the second half isn't. Next action: when a slot frees, a
consolidation sets the claim `blocked → open`. Start from the preserved prototype
`origin/build/mtf-fold-full-f8` @ `16f37aa2596273911d02219ad9d8da6da78c8fb8`, and its
frozen Step 1/2 `stop_test` applies unchanged. No physical evidence exists for any
mtf-fold arm, so none of the three rows can move to default before that.

The same 2 December deferral (#2251) also blocked `fallback-walk-footprint`,
`scanner-adaptive-seam-composed` and `segmented-scratch-rss-trim-rescue` on the same
hold. Each claim records its own reopen condition. They are outside this audit's
mechanism and are noted here only so a consolidator can read them.

## Stale production comment (not edited: shared production file)

In Cargo.toml, `a6b-endpoint-redesign` still says "Retain until i9 paired A/B evaluation
is read". That evaluation was read as STOP (frontier/deltas/2026-11-27-a6b-endpoint-i9-verdict.md).
The #2592 owner should update or remove the flag when that port lands.

## Lineage-blocked decoder PRs (read-only custody at 22:30Z)

#2386 (fused-adaptive-open-stack), #2438 (direct-mtf-fwd-dense-anchor-pool), #2490
(avx2-rle2-collapsed-huff-mtf-open) and #2576 (wavefront-factored-column-constructor)
each have a live hold on origin. #2398's claim `direct-mtf-rolling-slab-open` is under
an open flag, with the rolling-slab capacity repair held. All are research-only PRs
under `research/` with no ledger row. None is a production default candidate until a
port PR with physical evidence exists. They are not duplicated here.
