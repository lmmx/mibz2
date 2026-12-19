# hot-loop-chain-settle-crc: frozen comparison contract

Frozen 2026-12-19 before the 15-round timing runs, after a 3-round exploratory pass (exactness
check plus an unpaired look at the arms; recorded in `results/explore-3round.txt`, which is not evidence).

## Question

Does fixing what the compiled-loop audit found in Open's page settlement (`PageSettlement::<true>::settle`
plus the CRC-32 kernels it calls) cut settlement time, and is the cut large enough to matter to a
whole decode?

## Contract

- Input: every `settle` call that the shipped decoder makes on the 233 Open blocks of Wikidata x4
  (`corpora/wikidata.bz2`, SHA-256 `82f65ace…c29915`), `22,406` calls and `209,786,291` bytes. The calls
  were captured from `decode_parallel(.., 4)` at `a3dff72abe` with `capture.patch`.
  `text_x4` (`ab gen DIR 4`, `text.bz2` 2,378,190 bytes) reaches no Open block and so no
  `settle` call. It is screened only as CRC kernel work: `update_with` over its decoded bytes
  in 64 KiB tiles, which is the stock path's `unrle_in_place` tiling.
- Arm A: a verbatim copy of `settle` and of the kernels it calls (`verbatim.rs`). V0 runs the same
  kernels through the parameterised copy as a control.
- Exactness: before any timing, every arm must match A on every call: return value, `at`, `raw`,
  `dest`, `crc`, `d` and an FNV fingerprint of `out[..d]`. The harness asserts this, and an arm
  that is not exact is void. The `text_x4` CRC arms must equal the bytewise reference on every tile.
- Timing: settle-only cycles (`rdtscp`/`lfence` around each call, excluding the per-call input
  copy). The paired medians come from 15 interleaved rounds in rotated order, run in two builds:
  the default release build and `RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`.
  Both builds run on the same VM, with no other load from this session.

## Keep / kill rule

1. **Step keep** requires a paired median vs A at or below `0.95` in **both** builds, a paired
   maximum below `1.00`, no new stack spills in the kernel loop (spill audit) and exactness.
2. **Production keep** (register a production-port claim) requires a step keep **and** a
   whole-decode estimate of at least `1.0%`. That is the i9 1T noise floor named in
   elimination-chain section 4 and in dead-ends row 67, which gives CRC's whole-decoder value
   on the i9 as "~1% of worker time at most". The estimate is the step gain times settle's
   measured share of decode CPU on this VM.
3. Otherwise **kill**, with a `frontier/dead-ends.tsv` row. An arm whose instruction set the i9
   (i9-10900K, Comet Lake) lacks (V5, VPCLMULQDQ) cannot be a production keep for the i9
   target. It is reported for the record and is not ported under this claim.
