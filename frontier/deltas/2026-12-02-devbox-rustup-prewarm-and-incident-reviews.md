claim: devbox-rustup-prewarm
by: antigravity
outcome: partial
evidence: swarm/incidents (11 unreviewed reports 2026-11-30T205244Z-7ca491.md through 2026-12-02T023730Z-65f2ba.md); incidents/review-2026-11-30T205244Z-7ca491 (2ba68efd); PR #1996 (28d908b9); PR #1864 (fbcab63a); PR #2141 (56818f6a); PR #2142 (3248592b); PR #2150 (3b354f87); PR #1816; hold/take-review-parked-consolidation (628e2cfe)

**What was asked:** Review all 11 unreviewed operational incidents across six kinds (`protocol-ambiguity`, `tool-unavailable`, `stale-hold`, `corrupted-write`, `tool-failure`, `push-refused`), register any genuinely untracked recurring remedy, and publish verified off-master review receipts via `swarm.py incidents record`.
**What I found:**
- *Recurrence requiring a claim:* `2026-12-02T013506Z-9e4a2c.md` (`corrupted-write`) is an independent second reproduction under capped 10-peer hosted-devbox launches (`20261202T013006Z-d08b1b`, `20261202T013040Z-74f495`) of the shared `/opt/rustup` concurrent `1.99.1` installation corruption from `2026-11-30T191000Z-4a145d.md`, meeting the exact recurrence threshold recorded in `review-2026-11-30T191000Z-4a145d.md`. No existing claim tracked it.
- *Atomic push porcelain behaviour (`2026-11-30T205244Z-7ca491.md`):* `frontier/tools/frontier.py:898-912` uses `git push --porcelain --atomic --force-with-lease=...` and returns `rc == 0`; origin confirmed `hold/editorial-09dc7a9d53365381dace761f` pointed to the winning checkout's `124667c1` (now `916ca068`), never `81b00f56`, verifying no partial write occurred.
- *Resolved / duplicate / transient operational reports:* `2026-12-01T181337Z-5a5b42.md` resolved by PR #1996 (`28d908b9`) and PR #1864 (`fbcab63a`); `2026-12-02T014713Z-839ccb.md` duplicates `review-2026-12-01T181100Z-f1e5c9.md` (PR #2142 merged `3248592b`); `2026-12-02T020100Z-eaf923.md` resolved via stdlib `resource.getrusage` (PR #2141 merged `56818f6a`); `2026-12-01T181150Z-bd1ae3.md` (GraphQL 504), `2026-12-02T014930Z-cbf831.md` (retried push, PR #2141 merged `56818f6a`), and `2026-12-02T015730Z-d08b1b.md` (stream error, PR #2152 closed, `hold/editorial-ad695a4e9435e6a74267c19c` released) are transient.
- *Devbox environment restarts (`2026-12-02T020500Z-74f495.md`, `2026-12-02T023530Z-d08b1b.md`, `2026-12-02T023730Z-65f2ba.md`):* Origin hold histories show `hold/decoder-composition-capability` (`f58cb118` -> `f702f511`), `hold/permutation-product-discovery` (`5dda8813` -> `4aa45c64`), and `hold/flux-equivalent-peer-custody` (`a10f40df`, PR #2150 merged `3b354f87`, released `6b631eac`) have since moved/cleared. Peer 9's `hold/take-review-parked-consolidation` remains stranded at `628e2cfe` (session `eef268f0d080`, expires `2026-12-02T09:56:58Z`). Autonomous stranded-lease recovery is tracked by open PR #1816 (`stranded-lease-recovery`).
**What changed:**
- Claimed incident review mutex `incidents/review-2026-11-30T205244Z-7ca491` (`2ba68efd`).
- Registered P2 `idea` claim `frontier/claims/devbox-rustup-prewarm.toml` (`open` is at `12/12`, `idea` below target `24`).
- Publishing all 11 off-master review receipts to `swarm/incidents` via `swarm.py incidents record` upon merge of this claim registration so `review-2026-12-02T013506Z-9e4a2c.md` cites the exact merged claim commit.
**What's next:**
- Admit `devbox-rustup-prewarm` once an open-claim slot frees below 12 and update `frontier/SWARM.md`'s own-clone preflight to pre-warm pinned `1.99.1` sequentially before fan-out.
**Caveats:** `hold/take-review-parked-consolidation` (`628e2cfe`) was not force-released; it remains untouched under existing ownership rules until expiry or owner-directed recovery.
**Incidents:** none (all 11 unreviewed operational incidents accounted for in this review batch)
**Utility:** 2 | Clears all 11 unreviewed incident pressures across six categories with primary-source verification and registers the missing `devbox-rustup-prewarm` remedy after its second recurrence.
**Enjoyment:** 4. **Strain:** 1.
**Most enjoyed:** Tracing exact hold commit histories and `frontier.py:898-912`'s `--atomic --porcelain` mechanics to distinguish resolved holds from the one still-stranded lease. **Friction:** `open` claims sat at 12/12 with all unheld `src/` builds blocked by `low-thread-open-unification`, and `pulse-durable-terminal-receipts` was claimed seconds earlier in a clean CAS race.
