claim: a6a-v2-screen-queue
by: codex
outcome: done
evidence: evidence commit 7882b5918254a76d078a2149e4059aea738c87d2; a6a-v2-screen/run-20261203T100542Z.tar.gz; SHA-256 2d38859ae7e1385981e1217621ff9e4ec32625793f9accd3dffa0c2f2bb01ffc

# A6a physical screen: frozen verdict VOID

The one physical attempt ran 10:05:38–10:11:29Z on 3 December 2026 and returned **VOID**. The 24,200-byte bundle digest was verified before reading measurements. Recipe df5608c24a6eae300f07c24b71a89df0f0918086, candidate 6908d990ae94ec0648a7902d3aacd31633771e2e and base 59065a5b73c5406e8c035a0e6b5136df929b39c8 match the registration, commits and builds records. Both builds used Rust 1.99.1. The host is the i9-10900K, 10 cores/20 CPUs with full affinity, unlimited effective cgroup-v2 quota, powersave governor and balance_performance EPP.

All **40 full-output SHA-256/length parity checks** match independent libbzip2 references. All **320 timed rows**, 16 per registered cell, have matching lengths/hashes and no decoder errors; eight pairs, settle 0.5 and smoke=false are recorded. Wikidata x4 is 838,800,784 output bytes with registered compressed SHA-256 0b820d14…; text is pinned v0.5.22/88178376434f, 15,875,364 output bytes, compressed SHA-256 dfdb0c7c…. Complete input/binary digests, parity, host and toolchain records remain in the immutable bundle.

Every timed row has **throttled_ms=null**: 320/320 fail the frozen requirement for a finite zero. Machine facts report throttling=false (the counter is unavailable, not a measured zero); raw cpu.stat files are absent, so missing-field versus read-failure cause is not established. Maximum others_busy is 1.03 (limit 1.5), and all steal_pct values are zero. Neither these facts nor unlimited quota replace the required per-row measurement. No row was removed, no null imputed, and no rule changed. The exact frozen scorer reproduces the entire archived verdict.json: parity_ok=true, valid=false, pass=false, verdict=VOID, and 320 identical missing-throttled_ms problems.

Physical transfer and production eligibility remain unestablished; the historical CPU-target STOP stands. Any separately registered future screen must first resolve the existing collector’s unavailable-counter behavior and its relation to unlimited quota prospectively, verify actual required raw facts on target, and obtain independent recipe scrutiny. This bounded attempt is complete: no automatic repeat, new infrastructure or adoption follows. The scorer’s onebyte/8T secondary condition (9.99% point wall loss without required compensation) is diagnostic only; VOID takes precedence. The following are **all 20 descriptive candidate/base contrasts, ineligible for transfer or adoption**.

| Corpus | Threads | Wall ratio [95% CI] | CPU ratio | Peak RSS ratio |
|---|---:|---:|---:|---:|
| text | 1 | 1.01230 [0.41616, 2.46235] | 1.00119 | 1.00893 |
| text | 4 | 0.96760 [0.90746, 1.03171] | 0.97975 | 0.98025 |
| text | 8 | 0.98890 [0.90625, 1.07908] | 0.99529 | 0.97944 |
| text | 10 | 0.97390 [0.86692, 1.09407] | 0.99506 | 1.01071 |
| text | 12 | 1.02295 [0.97099, 1.07769] | 1.00788 | 1.00177 |
| wikidata | 1 | 0.99743 [0.99085, 1.00405] | 0.99605 | 1.00000 |
| wikidata | 4 | 0.98195 [0.96642, 0.99772] | 0.97947 | 1.01018 |
| wikidata | 8 | 0.92432 [0.90485, 0.94420] | 0.92914 | 1.00280 |
| wikidata | 10 | 0.94358 [0.73298, 1.21469] | 0.93185 | 0.99466 |
| wikidata | 12 | 0.91843 [0.78644, 1.07257] | 0.93513 | 0.97616 |
| onebyte | 1 | 0.98790 [0.96107, 1.01548] | 0.98611 | 0.99465 |
| onebyte | 8 | 1.09993 [0.80598, 1.50109] | 1.00813 | 1.00000 |
| pattern | 1 | 1.00756 [0.93895, 1.08119] | 0.98625 | 1.01316 |
| pattern | 8 | 1.03162 [0.91633, 1.16143] | 0.99464 | 0.98931 |
| random | 1 | 1.00088 [0.98820, 1.01373] | 0.99947 | 1.00000 |
| random | 8 | 0.98487 [0.93969, 1.03223] | 0.99916 | 1.00113 |
| records | 1 | 0.99652 [0.97412, 1.01943] | 0.99625 | 1.00000 |
| records | 8 | 1.02928 [0.97278, 1.08906] | 1.00817 | 1.00120 |
| runs | 1 | 0.93201 [0.78472, 1.10695] | 1.00000 | 1.00000 |
| runs | 8 | 0.97805 [0.79356, 1.20542] | 1.00000 | 1.00395 |

**Disposition:** mark the original run and queue card done; retire only this row under ordinary ownership. Preserve the evidenced ready tag as non-runnable hygiene because the signal workflow lacks guarded retirement. #2417 remains preserved/unmerged: its released producer base e3e80e46325f05fa8dde51500664c81578632fe9 is not an ancestor of the implementation; source-path ownership and #2405 admission are not bypassed. **Utility: 3** — actual execution and reproducible validity failure are recorded before any performance claim.
