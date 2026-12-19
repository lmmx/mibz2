# The critical path of Open's page settlement (RLE1 check, expansion and CRC-32)

*19 December 2026. This is a copied-kernel screen of `PageSettlement::<true>::settle`
(`src/open/out_tail_tour.rs`) and the CRC-32 kernels it calls (`src/crc.rs`), at `a3dff72abe`.
It replays every one of the `22,406` `settle` calls the shipped decoder makes on the 233 Open
blocks of Wikidata x4 (`209,786,291` bytes). The method is that of
`docs/journal/2026-12-19-elimination-chain.md`. The harness, variants, the capture patch and the
raw `llvm-mca`, audit and timing outputs are in `research/explorations/hot-loop-chain-settle-crc/`.
The contract and the keep/kill rule were frozen in its `RULE.md` before timing. Measurements ran
on a 4-vCPU KVM Xeon at 2.30 GHz (TSC) with AVX-512 and VPCLMULQDQ: a newer core than the i9's
Skylake-derived Comet Lake. The toolchain was `rustc 1.99.1` and `llvm-mca 18.1.3`.*

**Result.** Unlike the elimination step, the settlement loop has no spill, no store-to-load
forwarding and no reload hazard. Its fold loop is bound by port 5, at 14 µops per 64 bytes on
Skylake, and the rest of its cost is fixed work paid once per call. Two variants cut settlement
time by 9.5% and 11.5% in both builds, exactly. Settlement is only about 3.9% of decode CPU,
though, so the best of them projects to about 0.45% of a whole decode. That is below the 1.0% i9
noise floor the rule set, so no arm is ported. The result is recorded as kills, with the
mechanism scoped.

## 0. Where settlement sits and how much it costs

Settlement runs on the tour's direct route, the one `decode_parallel` workers take for Open
blocks. The sequential `decode` never reaches it: its compact route ends in `finish`, and
`text_x4` has no Open block at all. Each call commits one chunk of about 8 KiB: median
`9,158` bytes, range `4` to `24,673`.

| path | calls | bytes |
|---|--:|--:|
| fused kernel finds no quartet; RLE1 check and CRC done in one pass | 18,963 (84.6%) | 84.6% |
| fused kernel hits a quartet; `find_runs`, expansion, then `update_with` over the chunk again | 3,392 (15.1%) | 15.3% |
| quartet in the commit/carry seam (fused kernel skipped) | 21 | — |
| shorter than the 129 bytes the fused kernel needs | 30 | — |

On a hit, the bytes before the hit block (37.6% of the hit calls' bytes) have already been
folded, and the fallback then folds them again.

**Share.** Arm A spends `16.6 ms` in `settle` over all 233 blocks, or `12.6 GB/s` with the
chunk L1/L2-hot, as it is in production straight after spelling. Three runs of
`decode_parallel(.., 4)` on the same VM took `0.43 s` of CPU (user + sys; `0.30 s` user).
Settlement is therefore **3.9%** of decode CPU, or 5.5% of user CPU. That is consistent with
row 67's i9 bound of "~1% of worker time at most" for CRC alone.

## 1. The critical path (`llvm-mca`, real assembly)

The fused loop body, per 64 bytes, compiled in `clmul_update_clean_rle1_avx2`:

- 48 instructions and 50 µops: 4 unaligned 256-bit loads, 2 `vpcmpeqb`, 2 `vpmovmskb`, about
  14 scalar ops on the quartet masks, 4 `vpshufb`, 2 `vextracti128`, 8 `vpclmulqdq` and 8 `vpxor`.
- `-mcpu=skylake`: **Block RThroughput 14.0** cycles per 64 bytes. Port 5 is under 93.7%
  pressure: 8 clmul, 4 shuffles and 2 extracts, every one of them restricted to p5. Port 0 is at
  45%, port 1 at 35% and port 6 at 38%. The results are identical with `-noalias=true` and
  `-noalias=false`, because the loop has no stores. The bottleneck analysis attributes the
  interference to `vpclmulqdq` and `vextracti128` on SKLPort5 at 98% probability.
- `-mcpu=sapphirerapids` (the VM's class of core): Block RThroughput 10.0, with p5 at 89.6%.
- The loop-carried chains are the four CRC lanes, `vpclmulqdq` (7 cycles on Skylake) then 2
  `vpxor`, for 9 cycles a lane. The four lanes are independent, so their latency hides under the
  14-cycle port bound. The quartet-mask carry (`prev_top2`: `shr`, `lea`, `and`, `or`) takes
  2–3 cycles. **The critical link is port-5 throughput, 14 cycles per 64 bytes, about
  4.6 B/cycle**, not a dependency chain.
- The stock `clmul_update` that the fallback calls has 31 instructions and Block RThroughput
  12.0 (8 clmul and 4 shuffles on p5).

**The audit** (`results/spill-audit-*.tsv`, both builds):

- (a) Cold paths inlined into the loop: none. Every kernel has a 0-byte frame and no `rsp`
  reference inside the loop. The early `return None` exits the loop.
- (b) Partial store-to-load forwarding: none in the loop, which has no stores. The finish stores
  four 16-byte lanes to a 64-byte stack array and then reads them with 4-byte and 1-byte table
  loads. Each of those loads lies inside its store, so it forwards.
- (c) Loop state reloaded from memory each iteration: none. The lanes, the fold constants and
  `prev_top2` stay in registers.

`settle` itself, which runs once a call, has a 120-byte frame, 64 `rsp` references and 18 calls
in arm A. Those costs are paid per 9 KiB, not per byte.

What remains is fixed per call, so it is worth naming:

- (i) The **finish**: four lanes stored, a 64-byte slice-by-16 table pass from state 0, then 1–64
  remainder bytes by table. That runs 22,406 times a decode. The stock path pays it once per 64
  KiB tile.
- (ii) On the **hit** path, everything folded before the hit is folded again.

## 2. Dead-ends check (`frontier/dead-ends.tsv`)

- **Row 47** (crc32-bzip2-dissection): it found "256-bit vpshufb + vextracti128 (A5) burns the
  saved Port-5 uop on vextracti128 (12.0 P5 uops/64B, -1.6..+8.0%)". V1 is that same mechanism
  inside the fused kernel. It was re-measured here only because the fused loop has 2 extracts
  already: the shuffles fall 4 → 2 and the extracts stay at 2, so p5 goes 14 → 12, where row 47
  went 12 → 12. Row 47's movbe/bswap and shallow-ring offloads are not repeated.
- **Rows 47, 60 and 67** (8-slot AVX2 ring, 8-lane vpclmulqdq and zero-table Barrett): this
  ring passed isolated tests and then failed at the whole decoder, at i9 wikidata/1T 1.0025
  [0.9915, 1.0137]. Row 67 found that "CRC's whole-decoder value on the i9 is ~1% of worker time
  at most" and that the arm should not be re-run, and it is not. What is new here is the
  *per-call* cost that settlement's 8 KiB chunking creates. It multiplies the finish about
  100-fold over the stock path's 64 KiB tiles. V2 changes only the finish, not the bulk fold.
- **Row 19** (single-pass RLE1+CRC) and **row 121** (code-keyed CRC summaries): they bound
  fusing and summarising. V4 and V6's prefix reuse is neither of those. It keeps a register the
  fused kernel has already computed.
- **Row 186** (model-calibration) prices settlement as a computed stage (W1 1.04, W10 0.98). This
  screen supplies a measured per-path cost for it.
- No row covers VPCLMULQDQ on ymm (V5). Row 47's "8-lane vpclmulqdq" uses the xmm instruction.

## 3. Variants and measurements

Every arm was exact against A on all 22,406 calls before any timing. The check compared the
return value, `at`, `raw`, `dest`, `crc`, `d` and an `out[..d]` fingerprint. The values are
paired medians over 15 interleaved, rotated rounds of settle-only `rdtscp` cycles.

| Arm | Default ms | Default vs A (min–max) | JCC-32B ms | JCC-32B vs A (min–max) | loop: insns / p5 bound (SKL) / frame / loop `rsp` | Verdict |
|---|--:|--:|--:|--:|--:|---|
| **A** (verbatim) | 16.606 | 1.0000 | 16.602 | 1.0000 | 48 / 14.0 / 0 / 0 | baseline |
| V0 (control) | 16.525 | 0.9952 (0.954–1.030) | 16.616 | 1.0001 (0.961–1.015) | 48 / 14.0 / 0 / 0 | control |
| V1 (256-bit `vpshufb`) | 16.511 | 0.9884 (0.916–1.030) | 16.399 | 0.9852 (0.972–1.008) | 47 / 13.0 / 0 / 0 | **KILL** (row 47 again) |
| V2 (clmul finish) | 15.043 | **0.9047** (0.835–0.929) | 15.067 | **0.9078** (0.893–0.981) | 48 / 14.0 / 0 / 0 | step keep; **KILL** (rule 2) |
| V3 (V1 + V2) | 15.074 | 0.9045 (0.842–1.014) | 14.982 | 0.9020 (0.874–0.917) | 47 / 13.0 / 0 / 0 | **KILL** (max ≥ 1.00) |
| V4 (V3 + prefix) | 14.696 | 0.8853 (0.808–0.904) | 14.648 | 0.8835 (0.846–0.914) | 47 / 13.0 / 0 / 0 | step keep; **KILL** (rule 2) |
| V5 (ymm VPCLMULQDQ) | 13.053 | **0.7858** (0.726–0.830) | 13.070 | **0.7863** (0.755–0.811) | 96 per 128 B / — / 0 / 0 | step keep; **KILL** (rule 3: no VPCLMULQDQ on the i9) |
| V6 (V2 + prefix) | 14.689 | **0.8852** (0.806–0.917) | 14.676 | **0.8823** (0.854–0.971) | 48 / 14.0 / 0 / 0 | step keep; **KILL** (rule 2) |

On `text_x4` the CRC alone runs over 64 KiB tiles, 15 rounds (`results/crc-text-x4-*.txt`):

| kernel | default | JCC-32B |
|---|--:|--:|
| `update_with` | 24.6 GB/s | 23.5 GB/s |
| V2's finish | 1.004 | 1.005 |
| ymm (V5's kernel) | 0.911 | 0.892 |

The finish is not worth changing once it is amortised over 64 KiB.

### Why each arm landed where it did

- **V2** saves about 70 ns, roughly 160 cycles, per call. The four lanes are reduced by three
  independent folds and an XOR tree. The remainder is folded 16 bytes at a time, and one 16-byte
  table step replaces A's 64-byte table pass and its byte-at-a-time remainder. The bulk loop is
  unchanged (`llvm-mca` 14.0), which is why the whole gain is per call.
- **Prefix reuse** (V6 over V2) saves another 2%: about 104 ns per hit call, over the 3,392 hit
  calls. Expansion only moves bytes at and after the first run, which starts no earlier than
  64b − 2. The register the lanes held at the hit is therefore the CRC of a prefix the fallback
  would otherwise fold again.
- **V1** removes 2 of the 14 p5 µops (`llvm-mca` 14 → 13), but that is worth only 1.2–1.5%, within
  noise. V3 shows that V1 adds nothing on top of V2. This scopes row 47 to the fused loop as well.
- **V5** halves the port-5 work for each 64 bytes, from 14 to about 6 µops. It is the only arm that
  moves the bulk rate: 21% on settle and 9–11% on plain CRC. It is not available on the i9.

## 4. Whole-decode effect estimate

| arm | settle gain | share of decode CPU | estimated whole decode |
|---|--:|--:|--:|
| V2 | 9.5% | 3.9% | 0.37% |
| V6 (best SSE arm) | 11.5% | 3.9% | 0.45% (0.63% of user CPU) |
| V5 | 21.4% | 3.9% | 0.83% (1.18% of user CPU) |

Each estimate is the step gain multiplied by settlement's 3.9% share of decode CPU. Each falls
below the frozen 1.0% production bar, which is the i9 1T noise floor (row 67; elimination-chain
section 4). So **no production-port claim is registered**, and V2, V4 and V6 are recorded as step
wins killed for whole-decode value.

V5 is excluded in any case, because the i9 lacks VPCLMULQDQ. On cores that have it (Ice Lake
and later, Zen 3 and later), the same kernel would also speed up the stock path's CRC by about
9–11%. That is a lead for whichever investigation next prices CRC on such a machine; this claim
does not pursue it.

## 5. What this says about the hot-loop chain

Settlement is the counter-example to the elimination step. Its loop was already free of the
three hazards, so the instruction and µop count on port 5 *is* the critical path. The only
real cuts are per-call fixed costs (the finish, and re-folding on hits), and they are bounded by
settlement's small share. If settlement ever grows (smaller chunks, or Open covering more
blocks), V6 is the port to try first. Its finish and prefix hand-back are new code in
`unsafe` target-feature kernels, so a port would carry B5.
