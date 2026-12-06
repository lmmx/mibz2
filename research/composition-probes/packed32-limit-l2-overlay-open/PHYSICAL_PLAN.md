# Physical i9-10900K Transfer Specification (`packed32-limit-l2-overlay-open`)

**Status:** Ready-to-wire specification only. Zero queue mutations (`bench/workstation-queue.txt` untouched), zero root `src/` edits, zero ready tags pushed. Physical Core i9-10900K elapsed wall scaling remains **`UNKNOWN`** until run on the workstation under the active rootless Podman housing (`workstation-podman-housing`, PR `#2482`) and `bench/cooperative/LIFECYCLE.md` authority.

---

## 1. Scientific Question for Physical i9-10900K (Comet Lake, 10C/20T, 256 KiB L2, 20 MiB L3)

On the 2-vCPU Haswell VM (`REPORT.md`), co-designing direct `PackedWord32` emission (`M1`), lifetime-overlaid zero-memset `OutQ16/tape` (`M2`, `shared_u16 = 560–608 KiB`), and compile-time-`BITS` bounds-check-free `chase_batch_const::<8, BITS>` + `SLAB = 8 KiB` (`M3`) inside the `#2436` L3-bounded zero-handover pool (`cap8`) produces two Pareto-frontier candidates:

1. **`M3_ovl512_L16_k8_s8`** (`L=16, K=8, A=32, SLAB=8 KiB`, `openKB = 1,831.8 KiB` [`-30.5%` vs `C3_v6_priv_p32`]): lowest `Ir`, lowest `L2_256K` misses, and **`-55.6%` `L3_2M` misses vs `#2391`** (`-28.1%` vs `C3_v6_priv_p32`), `-12.3%..-13.4%` `1t_cold16` CPU and `-9.5%..-11.4%` `par2` CPU vs `#2391`.
2. **`M3_ovl512_L32_k8_a64_s8`** (`L=32, K=8, A=64, SLAB=8 KiB`, `openKB = 1,822.6 KiB` [`-30.9%` vs `C3_v6_priv_p32`]): **`-20.9%` `Bcm`** vs `#2391`, fastest `1T` (`-13.4%..-14.9%` `1t_cold16` CPU vs `#2391`), trading `+31%` higher `L3_2M` misses (`497.9K` vs `378.9K`) for `-42%` fewer `A6b` thick strips.

**Physical question to settle on i9-10900K:**
- Does `M3_ovl512_L16_k8_s8` break through Comet Lake's 20 MiB L3 cliff at `8–10` physical cores (beating both shipped `BzReader` [`174.9 ms` on Wikidata ×4] and `#2391` [`194–212 ms` at 8–10T]) via its `-55.6%` `L3_2M` miss reduction and `1.83 MiB/worker` hot footprint?
- Does `M3_ovl512_L32_k8_a64_s8` lead at `1T–4T` while `M3_ovl512_L16_k8_s8` leads at `8T–10T`, or does one configuration dominate across `t ∈ {1, 4, 8, 10}`?

---

## 2. Proposed `bench/cooperative/` Schema-2 Recipe Plan

- **Investigation:** `decoder-composition--packed32-limit-l2-overlay-open`
- **Purpose:** `screen` (diagnostic physical transfer; not production adoption — production adoption requires a separate C6 claim after root `src/` integration and independent B5/safety review if any unsafe were ever added; note this crate is 100% `#![forbid(unsafe_code)]`).
- **Preconditions before queueing:**
  1. `workstation-podman-housing` (PR `#2482`) integrated and rootless Podman execution path active on the workstation (or explicit owner confirmation of the active workstation housing).
  2. Existing physical transfer runs (`bench-zero-handover-transfer`, PR `#2456`) reconciled so controls are not duplicated.
- **Arms (5 matched roles, all verified SHA-256 identical on every corpus/thread count):**
  1. `ship`: shipped `mibz2::BzReader` (production baseline)
  2. `c1_2391`: `#2391` `C1_2391_orig` (physical i9 anchor from `#2422`)
  3. `c_2436`: `#2436` `C_2436_vpool` (L3-bounded `cap8` pool control with `OutQ16` in `out`)
  4. `m3_l16`: `M3_ovl512_L16_k8_s8` (L2/L3-optimal candidate)
  5. `m3_l32`: `M3_ovl512_L32_k8_a64_s8` (1T/2T `Bcm`-minimal candidate)
- **Workload & Thread Matrix:**
  - Primary: pinned Wikidata ×4 (`4 × wikidata.bz2`, `838.8 MB` decoded) at `t ∈ {1, 4, 8, 10}` (physical cores only per `bench-coop-policy-smt` finding `a96aada8`, avoiding SMT oversubscription).
  - Guards: `text`, `records`, `random`, `runs`, `pattern`, `onebyte` at `t ∈ {1, 8}`.
  - Dual-build: `default` + `JCC-32B` (`-x86-align-branch-boundary=32 -x86-align-branch=fused+jcc+jmp`), Latin-square interleaved rounds (`n = 5` screen, `<= 12 min` bounded workstation budget), reporting elapsed wall, process CPU, `VmHWM`, and hardware `perf` counters (`cycles`, `instructions`, `branch-misses`, `LLC-load-misses`, `L1-dcache-load-misses`).

---

## 3. Frozen Physical Transfer Decision Rules

- **TRANSFER WIN:** `m3_l16` or `m3_l32` beats BOTH `ship` and `c_2436` disjointly (`95% CI upper <= 0.960×`) on Wikidata ×4 elapsed wall at `8T` and `10T` in both builds, with `0` guard regressions (`CI_lo > 1.03×`) and `VmHWM <= 1.15×` of `c_2436` (and strictly below `ship` and `c1_2391`).
- **REGIME SPLIT:** `m3_l32` wins `1T–4T` while `m3_l16` wins `8T–10T` -> record the crossover threshold and promote `m3_l16` (or thread-count-aware `LIMIT ∈ {16, 32}`) to a dedicated production-port C6 investigation.
- **OBSTRUCTION / STOP:** Neither beats `c_2436` on physical `8T–10T` elapsed wall -> archive hardware `perf` counters explaining why VM `-55.6%` `L3_2M` misses / `-11%..-15%` CPU did not transfer on Comet Lake.
