claim: permutation-constructor-golf--endpoint-packed-tie
by: codex
outcome: done
evidence: research/permutation-constructor-probes/endpoint-packed-tie/README.md; research/permutation-constructor-probes/endpoint-packed-tie/results/traffic-summary.json
verdict: STOP for both explicit packed proper-tie implementations

**Question:** do final alias-aware packed-u32 writes improve shipped Open Narrow proper ties on pinned Rust 1.99.1? Read the 00:37 schedule and #2982 first; baseline is unchanged cae52bc5, not the stopped half-link candidate.
**Result:** tie-first saves 8.070% data reads and 3.624% writes but adds 0.846% instructions in the actual constructor. The one distinct rescue nests the tie inside master's original outer comparison; it adds 0.974% instructions and 1.443% writes. Both fail the frozen screen. No elapsed slowdown or impossibility claim follows.
**Stack evidence:** actual instruction-address profiles, matched to explicit rsp memory operands, give baseline reads/writes 64,430,248/28,926,576; tie-first 55,429,258/27,818,941; nested 59,745,974/32,135,657. This is a measured subset, excluding implicit stack effects and external callees, not attribution of line-zero stores to spills.
**Exactness:** 431 real blocks / 209,700,196 decoded bytes match Plain under both Open routes; 431 columns / 209,706,557 rows pass all retained LF-arrow/word checks in Narrow and forced Wide/tight. All three join/rule fingerprints match 83e909c3184cd087. Full Open suite, guard corpus and malformed/CRC/truncation checks pass for the first arm; the nested arm has its own real and exhaustive Open checks.
**Preservation:** both patches, exact master/input/toolchain/binary pins, driver, test-only fingerprint audit, source and instruction-address profiles, disassembly, parsers and reproduction commands live in the investigation directory. Production, root build files and i9 queue are unchanged. No unsafe Rust added or changed.
**Next:** integrate this evidence-only contribution; neither tested arm proceeds to production or hardware qualification. A materially different lowering could revisit the surviving traffic saving, but no further layout sweep belongs to this completed budget.
**Incidents:** none; missing system Valgrind was resolved by disposable local package extraction.
**Utility:** 2 | Prices the exact packed-word opportunity and distinguishes executed stack traffic from static sites without shipping a losing instruction screen.
