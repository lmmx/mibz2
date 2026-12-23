# hot-loop-chain-mtf-front: frozen contract and decision rule

Claim `hot-loop-chain-mtf-front` (research only; no `src/` change). Frozen before any timing.

## Question

Is `runs::front_avx2_u8`'s literal loop (the MTF/RLE2 front of every records-route block) pinned
by spills, partial store forwarding or reloaded loop state, as Open's Narrow elimination step
was, and does a variant that removes what the compiled-loop audit finds beat a verbatim copy?

## Inputs and pin

- Kernel pin: `src/runs.rs` at master `a3dff72abe` (`extract.sh` copies it verbatim; the one edit
  is `pub`).
- Blocks: every records-route, pos256-free block, the blocks `front_compact` hands to
  `front_avx2_u8`, dumped at the same pin by `dump.rs`: 383 of 431 blocks of
  `corpora/wikidata.bz2` (SHA-256 82f65ace…, the Wikidata corpus; 233 of these are the Open
  blocks) and 52 of 52 of `text.bz2` from `examples/ab gen DIR 16` (text_x4, SHA-256 2329ab0e…).
  Dumps: wikidata 4eda6014…, text 0bb87658….

## Arms (all generated; `v.rs` is A plus const flags)

| arm | change from A | nearest dead-end row, and what is new |
|---|---|---|
| A2 | none: a second verbatim copy | control for noise and code placement |
| V0 | none: A through the flag generator, all flags off | control for the generator |
| V1 | STEPS rows addressed through one register (asm barrier), not base+index | none on addressing; row 58 (5) changed stores, not load operands |
| V2 | far move, next-word seek and long run marked `cold_path()` (no call) | row 58 (2) killed `#[inline(never)]` calls (YMM spills); this adds no call |
| V3 | f1 update as `alignr` + and/andn/or mask: 3 shuffles a near move, not 4 | row 58 (1) killed a *branch* on s<17; this is branchless and keeps 2-cycle-class f0 |
| V3b | V3 with `vpblendvb` as the select | as V3 |
| V4 | count RMW out of the loop; counts from the records after, two interleaved tables | row 58 (5) "direct f.counts" wrote `f.counts` in the loop; this removes the RMW from it |
| V12, V13, V123, V1234 | the combinations | — |

## Checks before timing

Every arm identical to A on every dumped block in return value, records, counts, length,
`trusted` and `injective`, starting from a dirty scratch. An arm that is not exact is void.

## Timing contract

`front-screen time DUMP 15 ARMS`, single thread pinned (`taskset -c 2`), one warm round then 15
rounds, the arms' order rotated each round, all blocks of the corpus per arm per round; paired
ratio per round against A; report median and min–max. Two builds: default release
(`codegen-units = 1`) and `RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`. Host:
4-vCPU Intel Xeon @ 2.30 GHz, family 6 model 207 (Emerald Rapids, Golden Cove-class cores),
not the i9's Skylake core; `llvm-mca -mcpu=skylake` carries the i9-side reading.

## Decision rule (per arm)

- **Void** if not exact.
- **Noisy run** if A2 or V0 lies outside 0.98–1.02 paired median in a build: that build is rerun
  once; if still outside, the run is reported as unresolved for that build.
- **KEEP** if its Wikidata paired median vs A is ≤ 0.970 in **both** builds, its text paired
  median ≤ 1.000 in both builds, and the spill audit shows no added stack references in the hot
  path (near move, same word, short run).
- **KILL** otherwise, with a dead-ends row for each measured kill of a new mechanism.
- A keeper's step-level gain is translated to whole decode with #3704's share (front 41.8 ms of
  448.3 ms single-thread Wikidata, 9.33%); a production-port claim is registered only if the
  projected whole-decode gain is ≥ 1.0% at 1T (the i9 1T noise floor named in
  `docs/journal/2026-12-19-elimination-chain.md`).

## Budget

At most about ten arms; VM time only; no i9 spend under this claim.

## Addendum 1 (frozen before V5 timing; first batch already measured)

The first batch (V1–V4 and combinations) was timed under the rule above; diagnostics (`diag`, not
exact, attribution only: no count update, no record store, no list move, Pass 1 only) then put
65% of the front on the bit walk itself on this host. Added under the same contract and rule:

| arm | change from A | nearest dead-end row, and what is new |
|---|---|---|
| V5 | the literal walk replaced: positions expanded branch-free a tile of 16 words at a time (byte LUT, 8 u32 lanes stored, popcnt advance), one counted loop a literal reading its successor; move, emit, long, count and checks A's | row 58 (5) "tight while w!=0" kept the per-word bit loop; this removes the per-word loop and `seek` from the literal loop |
| V5w | V5 with 64-word tiles | as V5 |

Also added: `fuzz SEED ARMS N`, synthetic blocks with refusals (about 20%), long runs, far moves
and tile edges; every exact arm must match A on them (refusals included) before timing.

## Addendum 2 (frozen before V1f timing; V5 and V5w already measured)

| arm | change from A | nearest dead-end row, and what is new |
|---|---|---|
| V1f | V1 with the row offset folded into the displacement: `lea` then `[reg - 64]`, one added uop a near move instead of V1's two | V1 (this investigation) left an unfolded `add reg, -64` |
