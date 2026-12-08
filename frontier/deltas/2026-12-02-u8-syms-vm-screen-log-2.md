claim: u8-syms-handover-build
by: claude-code
outcome: partial
evidence: 886778f7e519851fc6affedf244570a0fcf3a3cb:docs/journal/2026-12-02-u8-syms-port/log.md

**Preserved original log, part 2/2:** Concatenate the bytes after `<!-- original-log-part -->` in parts 1 and 2 to recover the original verbatim. Original SHA-256: `2a16d1a5f029abea84e73cc3b61f74cd59cf63341e2a6088c307cb314bfb6a90`; this part: `e9fb267c344f95c6f488a76d50e8ff38f4bf183d03b77b56975641a25836d653`. The split respects the existing 40-line delta limit. These are one historical log, not new evidence or decisions.

<!-- original-log-part -->
| wikidata 4T | 1.048 [1.007, 1.091] | 1.044 | 82 / 84 MB |

4T per-thread CPU medians: workers 0.555 vs 0.505 s, `mibz2-scan` 0.05 vs 0.05 s; branch runs saw
higher co-tenant load (others_busy 0.16 vs 0.06, steal up to 3.3%).

Inspection pass (the one allowed): `decode_runs_bmi2` codegen is unchanged in kind (0 `vzeroupper`,
60 `shlx`/`shrx` both; 3219 vs 3369 instructions). perf at 1T, 3 runs per arm, samples at 4999 Hz:

| function | master | branch |
|---|---|---|
| total | 2963 / 3058 / 3236 | 3168 / 3021 / 3457 |
| `decode_runs_bmi2` (S) | 230 / 241 / 235 | 233 / 233 / 256 |
| runs front (`front_avx2` / `front_avx2_u8`) | 208 / 220 / 205 | 213 / 211 / 228 |
| `induce_cells` (untouched) | 769 / 752 / 828 | 804 / 783 / 989 |

**Reading:** the two functions the handover touches are flat within run-to-run noise. The scanner's
part of the original prototype gain (`-7.45..-7.78%` A3, measured before #1343) was largely captured by
#1343, which already stages a `u8` chunk and widens only at its per-chunk flush; the residual is the
flush's 2-byte store, too small to see here. The `u8` runs front shows no paid gain on this
(AVX-512-class, 48 KiB L1d) VM. The 4T wall regression is within co-tenant noise but is not a gain.
Peak RSS falls ~2 MB at 4T, consistent with the handover's halved buffers and the only effect seen.

**Verdict (exploration, VM scope):** STOP. No measured S or W gain at 1T/4T; the remaining value is
the memory clause alone. Not i9 evidence: the claim's frozen i9 stop test was not run.
