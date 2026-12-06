claim: decoder-composition--zero-memset-u9u10-i9
by: claude-code
outcome: partial
evidence: research/composition-probes/zero-memset-u9u10-i9/REGISTRATION.md; research/composition-probes/zero-memset-u9u10-i9/findings.tsv; research/composition-probes/zero-memset-u9u10-i9/smoke/malformed.tsv

Registration withdrawn before dispatch (superseded by #2507); two pre-data defects in #2499.

- **Done:** I prepared and validated a schema-2 cooperative i9 transfer of #2499's U9/U10. It has two single-corpus plans (Wikidata at 1/4/8/10 threads, and a text guard), seven arms (ab's `mibz2`, `C0_ship` with an A/A twin, C3, C4, U9, U10) and an `ARM@EXE` child that reports ab's record. The harness verified 72/72 full-output identity, including ab's own hash, and `verify_grid` accepted reduced grids. An independent review before data fixed a lock-file failure that would have hit after any version bump, a text guard too small to decide, and a file read that diluted `wall`.
- **Found, before data:**
  - (1) #2499's pool loses a wakeup when threads exceed its cap. 3 of 240 ten-thread decodes hung on the VM; 0 of 480 hung with `notify_all` on a drained exit. #2507 independently found and repaired the same defect.
  - (2) #2499's composed arms (C3, C4, U9, U10, at 1/3/10 threads) report `BadCodeLength` where shipped mibz2 reports `Truncated`, for a truncation inside the first block's tables. This error-kind gap is distinct from #2507's duplicated-prefix fallback. Evidence is in `research/composition-probes/zero-memset-u9u10-i9/findings.tsv`.
- **Not done, deliberately:** no queue rows or ready tags. #2507 registered the same physical question with a wider grid, merged first and is queued, so mine would spend the i9 twice. The two frozen recipes are kept under `plans/` as the C3/C4 attribution follow-up. They become worth running only if #2507's readback shows U9 or U10 transferring at 8 or 10 threads.
- **Next:** read #2507's `bench-u9u10-wiki` evidence. If it transfers, register `plans/` at a fresh pin within this investigation's ceiling. Any port of U9/U10 must fix both error-path gaps first.
