claim: decoder-composition--output-hosted-links-cliff
by: antigravity
outcome: partial
verdict: L3-cliff-broken-by-hosted-edges-prototype
evidence: branch `research/output-hosted-links-cliff`, `research/composition-probes/output-hosted-links-cliff/` (`README.md`, `audit_models.py`, `analyze_cg.py`, `price_cliff.py`, `results/`, `patches/`, `harness/`)

# Output-hosted links break the 2 MiB L3 cliff; five cross-model contradictions resolved

On `0.5.38` (`8e2cd550`), deterministic Valgrind Cachegrind `3.22.0` (`I1=32K/8, D1=32K/8, LL=256K/2M/16M`) across 8 compiled arms on exact `wikidata.bz2` (`82f65ace...9915`) and held-out distinct `h06.bz2` (`0b33ed22...7ee69`, all `direct=false`, 70/70 malformed/boundary parity) established:

- **`host-a2-b2v9` (hosting `self.edges` in the block's own fresh `dst` buffer)** cuts **`-2,062,950` `LLd` (`-528.1 MB` x4)** over `a2-b2v9` and **`-2,265,142` (`-579.9 MB` x4)** over `stock` at `2 MiB` L3, collapsing the `2 MiB - 16 MiB` write-miss cliff by **57.1%** (`3.46M -> 1.48M` wr). On held-out `h06.bz2`, it cuts **`-2,103,067` `LLd` (`-134.6 MB` / `-1.10 B/B`, `-18.8%`)** vs `-1.9 MB` for `a2-b2v9`.
- **Non-additive LB64 interaction:** `LB64` reverses sign across LL sizes (`lb64 - b2v9`: `256K` `+291.9k`, `2M` `+138.5k` / `+35.5 MB` x4, `16M` `-332.9k` / `-85.2 MB` x4), and **doubles** its `2 MiB` penalty under hosting (`host-a2-lb64 - host-a2-b2v9`: `+234.6k` on Wikidata, `+65.3k` on `h06`) because `sq_packed`/`sq_heads` evict warm hosted `dst` lines.
- **Five contradictions resolved (`audit_models.py`):** C1 (`whole-call-pricing-0538` read PR `#4111`'s `256 KiB` L2 `dDL` as DRAM), C2 (`insitu-8` fell back to `StreamDecoder` because `whole_output_workers` requires `threads >= t.phys`), C3 (`pool-1.txt` uncontended `17 cyc/line` vs DDR4 `E2` bandwidth), C4 (`#4111`'s `60%` `U_ratio` factor matches `plan+finish` = `57.5%` of `api core-ms`), C5 (`4*m <= n` holds on `99.1%` x1 vs `87.4%` distinct; `4*m + tape <= n` drops to `1.7%` distinct).
- **A2 hidden tax:** `A2` (`#4109`) removes `-498.0k` `DLmw` from `memset`, but `run_out_u16_const_bits` absorbs `+288.0k` write-allocate misses (net `-280.6k` = `-71.8 MB` x4, not `-134 MB`).
- **Next step (Wave 2):** Capturing `host-a2-b2v9`'s `-528 MB` x4 cliff collapse on 10 workers requires either pre-`wire` `edited_length` or moving `wire + chase` into `Finish` (post-`Plan.len`), plus B5 review of the single `align_to_mut::<u32>()` conversion in `src/open.rs`. Remaining gap from `host-a2-b2v9 + A1` (`112.44 ms`) to `83.88 ms` is `28.6 ms` (no non-held stack reaches `83.88 ms` alone).

No `src/` changes on `master`, no production merge, no heavy CI, no i9 dispatch.

incidents: none
