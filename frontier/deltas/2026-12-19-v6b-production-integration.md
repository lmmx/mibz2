claim: v6-in-context
by: antigravity
outcome: done
evidence: attempt bench-v6-in-context-i9/20261219T180702Z-65c6354c7317 (evidence 867786a1, bundle sha256 93bf1d02...c54c4, 40/40 byte-exact, v6b KEEP); patch blob bfe720cc3d976d81cd1bc4c44af834dd989131d0; B5 ACCEPT (#3741 review 6424134165 at 8f9c9d8f) + independent node() B5 re-check (Reviewer instance: d8814f6af79544f1)

**What was asked:** integrate V6b (not V6) rebased strictly after PR #3714 (`81fa0b72d`), on condition of an independent B5 re-check of V6b's `node()` delta (direct link-word stores replacing `fill(0)`), clear `needs_louis` on `v6-in-context`, and record the owner direction in `docs/journal/decisions.md`.
**Independent B5 re-check of `node()` delta (Reviewer instance: `d8814f6af79544f1`):**
- **Source equivalence:** verified `research/explorations/v6-in-context/arms/v6b.patch` blob `bfe720cc3d976d81cd1bc4c44af834dd989131d0` matches `arms.json`, and `diff -u v6.patch v6b.patch` touches only the 9-line safe-Rust link-word zeroing in `Arena::node()`: replacing `self.a[at..at + L::STRIDE].fill(0)` with `const { assert!(L::STRIDE == 4 || L::STRIDE == 6) }` followed by explicit `self.a[at] = 0; self.a[at + 1] = 0; self.a[at + 2] = 0; self.a[at + 3] = 0;` (plus `at + 4` and `at + 5` when `L::STRIDE == 6`). The unsafe surface (`eliminate_narrow`, `NarrowArena`, `put_cold`, `narrow_sound`, `append_to`, `close`) is byte-identical to `#3741`-accepted V6 (`8f9c9d8f`, B5 review `6424134165`).
- **Invariant I proof:** every link slot of every allocated node (`0..4` for `Narrow`, `0..6` for `Wide`, including node 0 and node 1) is overwritten with `0` before `node()` returns, establishing the identical invariant I as `fill(0)` regardless of prior buffer contents. Extended `miri_construction_keeps_invariant_i` in `src/open/endpoint/out_scratch_flat.rs` to assert node 0 and node 1 link zeroing for both `Narrow` and `Wide` on `u32::MAX`-filled arenas.
- **Local verification:**
  - Mutation checks dropping each of the four link-word stores (`self.a[at]`, `at + 1`, `at + 2`, `at + 3`): **4/4 killed** (exit 101 each).
  - `cargo test --lib narrow` (debug, `debug_assert!(self.narrow_sound())` active): **6/6 PASS**.
  - `cargo test --release --lib narrow`: **5/5 PASS**.
  - `cargo test --lib open::b5`: **10/10 PASS** (1 ignored).
  - `cargo run --profile fuzz --example fuzz -- 30 3764` (debug assertions on): **3,288 cases in 30 s, 0 failures**.
  - `RUSTUP_TOOLCHAIN=nightly cargo miri test --lib -- miri_construction_keeps_invariant_i miri_eliminate_narrow miri_narrow_sound miri_eliminate_plain`: **5/5 PASS** (Stacked Borrows) and **5/5 PASS** under `MIRIFLAGS="-Zmiri-tree-borrows -Zmiri-strict-provenance"`.
  - Full `cargo test --tests`, `cargo test --no-default-features --lib narrow`, and `cargo clippy --all-targets --all-features -- -D warnings`: **ALL PASS** (0 warnings).
- **Verdict:** **B5 ACCEPT** for V6b's `node()` delta.
**What changed:** `src/open/endpoint/out_scratch_flat.rs` (V6b register-resident Narrow elimination with direct link-word stores + strengthened `miri_construction_keeps_invariant_i` for both `Narrow` and `Wide`); `docs/journal/decisions.md` (19 December 2026 owner direction and amendment verbatim); `frontier/claims/v6-in-context.toml` (`needs_louis` cleared); `frontier/ledger.tsv`; this delta. `frontier/dead-ends.tsv` stays append-only.
**i9 evidence (`bench-v6-in-context-i9`, `867786a1`, frozen verdict `v6b KEEP`):** Wikidata 1T paired wall 0.9854 [0.9824, 0.9884] (-1.46% default) and 0.9907 [0.9881, 0.9933] (-0.93% jcc32); 10T wall 1.0005 [0.9884, 1.0127] default and 0.9788 [0.9660, 0.9918] jcc32; perf stat 1T cycles 0.9892 / 0.9848; zero regressions on text guards; 40/40 byte-exact.
**What's next:** merge V6b PR under exact-head checks, then proceed to Step 3 (`par_fused` production default promotion for `PROMOTE_SCOPED(6c_6t, all_8t, all_10t)`).
**Incidents:** none
**Utility:** 3 | V6b integrated after #3714 with verified B5 soundness and -1.46%/-0.93% i9 1T wall reduction.
