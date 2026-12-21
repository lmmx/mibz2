claim: retained-rank-stack
by: factorial-stack-composition
outcome: done
evidence: retained-rank-stack-x4-default-i9/run-20261220T222701Z.tar.gz at 35be692ebe4f064b70d6e808c0344b5665fcd16e, SHA-256 6e6dc5567ba1c325afe3fd38fed8282f33c4169780b133202881d5f0fb2732c6, pin 274223792c2c95458e660e33a7be8a3f9be3497b (#3824)

**`PASS` (mechanism confirmed).** Targeted 40-round paired AB/BA rerun of `bench-retained-rank-stack-x4-default-i9` (`default` build, Wikidata x4 10T, comparing `par-fused,worker-kernel-stack` vs `par-fused,worker-kernel-stack,retained-ranks`) tightened the earlier wide CI from `bench-retained-rank-stack-i9` (`1.0097 [0.963, 1.058]`):

- Wall time (40 rounds): `103.2113 -> 101.6077 ms`, gmean **`0.97594`** (95% CI `[0.96176, 0.99032]`, width `0.02857`), RSS ratio `1.0011`.
- Machine-code parity (`asm_check.txt`): verified identical `front` (`%ymm`), `clmul` (`vpclmul`), and `wire` (`vpmaskmovd`) loops; `base` has `induced_out_scratch_flat` (3,003 lines, `retained.rs=absent`), `cand` has `induced_out_scratch_flat_with::<Narrow>` (3,342 lines, `retained.rs=present`).
- Comet Lake `perf stat` counters (100.0% enabled, zero multiplexing):
  - `instructions`: `0.94795` (`119,941,507,835 -> 113,698,365,262`, below predicted `[0.965, 0.988]` — stronger instruction reduction than forecast)
  - `cycles`: `0.97616` (`54,294,168,547 -> 52,999,986,615`, in range)
  - `L1-dcache-load-misses`: `0.99130` (`2,210,054,609 -> 2,190,821,828`, in range)
  - `l2_rqsts.miss`: `0.99431` (`1,819,047,681 -> 1,808,691,817`, in range)
  - `l2_rqsts.references`: `0.99205` (`4,146,797,322 -> 4,113,848,750`, in range)
  - `branch-misses`: `1.00285` (`468,592,500 -> 469,929,859`, in range)
  - `LLC-load-misses`: `0.98984` (`7,784,568 -> 7,705,479`, in range)

Both `default` (x4 10T `0.97594 [0.96176, 0.99032]`, x1 1T `0.9787`) and `jcc32` (x4 10T `0.9607 [0.949, 0.973]`, x1 1T `0.9792`) now confirm `retained-ranks` on `worker-kernel-stack` as KEEP with mechanism confirmed.
