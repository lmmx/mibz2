claim: explore--atlas-hill-climb-2026-12-20
by: factorial-stack-composition
outcome: done
evidence: atlas-stack-i9/run-20261221T021321Z.tar.gz at ff21a06c1dbabe3ca20630b44d7571ef657b18ee, SHA-256 42257b855b9f9d7b0c9292b3082dc2fa34dae81e74c3af7cfa5bc246faf65820, attempt bench-atlas-stack-i9/20261221T021316Z-61f817308192, pin 61f817308192eeee9728fbcdb44233ba8aba21e6 (#3814 + #3835)

**Verdict: `HOLD` (bundled `pf_wk_atlas` dragged down by `D5` regression).** Re-run completed cleanly (`exit 0`, 10m43s, zero subshell loss) after #3835 fixed `REF_B_BYTES[text]` in `run.sh`.

Wikidata x4 `10t_par_fused` (`n=12` paired rounds vs `pf_wk`, `101.27 ms` default / `101.54 ms` jcc32):

- **`pf_wk_d5` (`atlas-fused-seal-wire`): REGRESSED** — `default` `102.80 ms` (`1.0175 [0.9938, 1.0418]`), `jcc32` `103.45 ms` (`1.0209 [0.9976, 1.0448]`). Counters: `cycles 1.0132 / 1.0178`, `instructions 0.9987 / 0.9990`, `branches 0.9911 / 0.9911`, `branch-misses 0.9849 / 0.9848`, `LLC-load-misses 1.0391 / 1.0425`. Disjoint `endpoint.arena` bloated L2/LLC across 10 workers, flipping the single-thread kernel win (`-6.1% / -4.5%`) into a full-decode regression -> **dropped from the factorial factors**.
- **`pf_wk_h2` (`atlas-settle-v6`, `S`): WON both builds** — `default` `100.23 ms` (`0.9833 [0.9698, 0.9970]`), `jcc32` `101.02 ms` (`0.9888 [0.9724, 1.0054]`). Counters: `cycles 1.0008 / 0.9954`, `instructions 0.9971 / 0.9951`, `LLC-load-misses 0.9792 / 0.9876`.
- **`pf_wk_i1b` (`atlas-magic-avx2`, `M`): WON both builds** — `default` `100.27 ms` (`0.9858 [0.9638, 1.0083]`), `jcc32` `100.25 ms` (`0.9847 [0.9643, 1.0054]`). Counters: `cycles 0.9915 / 0.9930`, `instructions 0.9742 / 0.9747`, `branches 0.9438 / 0.9440`, `branch-misses 0.9806 / 0.9767`, `LLC-load-misses 1.1345 / 1.1567`.
- **`pf_wk_d1d9` (`atlas-elim-bm8,atlas-elim-v6c`, `B+D9`): WON both builds** — `default` `100.75 ms` (`0.9905 [0.9723, 1.0089]`), `jcc32` `100.33 ms` (`0.9820 [0.9660, 0.9983]`). Counters: `cycles 0.9962 / 0.9920`, `instructions 0.9910 / 0.9892`, `branches 0.9557 / 0.9557`, `branch-misses 0.9758 / 0.9690`, `LLC-load-misses 1.0017 / 0.9893`.
- **`pf_wk_atlas` (all 5 bundled, including `D5`):** `default` `99.55 ms` (`0.9755 [0.9608, 0.9905]`), `inmem` `102.89 ms` (`0.9750 [0.9594, 0.9908]`), `1t_oneshot` `0.9812 [0.9657, 0.9969]`; `jcc32` `100.78 ms` (`0.9998 [0.9635, 1.0374]`), `inmem` `103.83 ms` (`0.9913 [0.9807, 1.0019]`), `1t_oneshot` `0.9918 [0.9841, 0.9995]`; all 5 breadth guardrails (`text`, `runs`, `pattern`, `records`, `random`) reported `ok`.

Composition action: drop `F` (`atlas-fused-seal-wire`) and freeze the 6-factor Resolution-IV factorial `2^(6-2)_IV` over `{R, B, S, M, X, P}` (`I = R·B·M·X = R·B·S·P = S·M·X·P`).
