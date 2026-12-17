claim: explore--copy-list-from-bwt
by: antigravity
outcome: done
evidence: research/explorations/copy-list-from-bwt/registration.md, research/explorations/copy-list-from-bwt/README.md, research/explorations/copy-list-from-bwt/results/vm-runs.txt
verdict: STOP (ruled out); irreducible BWT coordinate-discovery floor is 276-634 ns/oracle_copy on Wikidata (8.4-19.2x over 33 ns/copy budget)

**Moonshot rank 6 (discovering a block's copy list from the compressed BWT for < ~33 ns/copy) is ruled out by a decisive STOP.** Tested 100% byte-exact and CRC-32 verified (`#![forbid(unsafe_code)]`) across 64 Wikidata blocks, 28 `docs_md` blocks, and 34 `rust_src` blocks in both default and `JCC-32B` aligned builds, charging setup, fresh output memory, RLE1, and CRC-32.

The structural census explains the obstruction immediately: on Wikidata (mean `n = 534,385 B/blk`), a greedy oracle copy list (`min_match = 8`, `min_dist = 32`) needs `3,912` copies/block (`35,897` literal bytes), while the BWT has `40,752` runs/block (`10.42` runs/copy), `29,482` singleton runs (`72.3%`, `7.54`/copy), and `204,265` non-contractible rows (`52.22`/copy) even if every unsplit `w >= 2` run were contracted for free. On `docs_md` (`50,945` copies/blk) `r/copy = 6.44`, `m_min/copy = 11.62`; on `rust_src` (`33,229` copies/blk) `r/copy = 5.08`, `m_min/copy = 15.03`.

On `JCC-32B` aligned builds, the irreducible coordinate-discovery floor alone (`floor_run_lf_build + floor_min_cycle_walk_8lane`, needed just to assign text-order `dst_pos` and `src_pos < dst_pos` before any copy-length or predecessor search) costs **`276.2 ns / oracle_copy`** (`1,080.3 us/blk`, `2.022 ns/B`) on Wikidata (**8.4× over 33 ns/copy**; default build `633.6 ns/copy`, **19.2× over**), **`399.6 ns / oracle_copy`** on `docs_md` (**12.1× over**), and **`323.8 ns / oracle_copy`** on `rust_src` (**9.8× over**). Charging fresh memory + RLE1 + CRC also doubles oracle execution from `0.188` to `0.370 ns/B` on Wikidata (`3.733 ns/B` on `docs_md`, `2.324 ns/B` on `rust_src`). A constructive exact BWT-to-copy-list prototype (`RunCopy`, `w >= 2` unsplit contraction + cycle-order first-visit emission) takes `2,913.7 ns / oracle_copy` (`3,356.6 ns / emitted_copy`) to find the list on Wikidata `JCC-32B` and runs `7.61×` slower total than shipped `decode_block::<OpenCells>` (`11.58×` on `docs_md`, `8.31×` on `rust_src`). No i9 run deserved.

Utility: 3 | Quantifies the exact BWT-to-copy-list coordinate-change lower bound (52.2 non-contractible rows/copy, >=276 ns/copy floor) and rules out rank 6 cleanly without i9 spend.
