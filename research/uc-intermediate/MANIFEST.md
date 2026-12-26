# Manifest (resumable state)

**Resume here after compaction.** Read this file, then [LOG.md](LOG.md)'s last entry, then the current
wave's `waves/WN/STATE.md`.

## Pins

| item | value |
|---|---|
| branch | `claude/focused-mayer-sr9l03`, cut from origin/master `29ce1ebc829a26a770188988df7dc0b1af9ec30c` |
| decoder under study | that master (0.5.38 + #4027), default features, x86-64 AVX2 |
| toolchain | Rust 1.99.1 (58cf8f9c3), Python 3 + numpy 2.5.3, Valgrind 3.22/3.24 when used |
| corpora | `corpora/wikidata.bz2` SHA-256 `82f65ace…c29915` (431 blocks, 233 Open); `corpora/wikidata-distinct.bz2` `cfa7f4a4…d92b00` (3,532 blocks, 2,968 full) |
| captures | x1: all 233 Open blocks (train ord < 117, held >= 117); distinct: every 25th full block, 119 (dev ord % 50 == 0: 60; held ord % 50 == 25: 59). Files pinned in `captures/*.sha256` |
| prior UC campaigns | inversion-discovery R0–R10 on `claude/peaceful-hamilton-f8pwye` (session "UC BWT Algo Discovery"); paid-inversion-climb on `claude/kind-davinci-g6kqat` (session "UC BONUS Search", decision note DECISION.md) |
| neighbouring evidence | H81 `research/stable-strip-positions` (HANDOFF.md); b2v9 `research/cheap-strip-constructor` (#4106); H81+LB64 `research/combined-h81-s-lb64-i9` (#4105); 0.5.38 traffic ledger `research/ten-worker-memory-traffic` (#4104) |

## Holds and authority

No frontier hold was taken. This is branch-local discovery that integrates nothing. It reads other
investigations' evidence and changes none of their files, PRs or holds. Any later integration step
takes the applicable claim first.

## Waves

| wave | question | state | verdicts | commit |
|---|---|---|---|---|
| W2 | SPI consumer check + two exact constructor kernels (E1) + retained-set frontier; S2-S5 closure tests; W1 held-out verification; destination ledger -> SPI integrated check, conditional checks, rescue critic, ranker (waves/W2/STATE.md) | **completed** (wf_1078427f-e86, 14 agents, 0 errors, ~161 min) | native lane empty. SPI **closed, checked**: consumer 23.57 ms x1 (E1), free-constructor ceiling 79.78 (checked) / 52.62 (rule-4 with W1 fixed terms); events 1.838 r TRAIN (28.58 M x1; 28.648 M over 233 blocks; HELD 1.947 r); best exact constructor (sequential merge + forward run-forest DFS) 386.54 ms x1 (393.16 guarded) = 11.07 ns an event + 4.10 a run, 7.3x the 53.83 admission line; net -422.7 TRAIN / -418.9 HELD (frozen first); exact 233/233 + 119/119; arena overflow on valid comma-dense input found and guarded (27/27 adversarial controlled). Lower bound preserved (CLOSURES W2 row 1), not repeated. Best checked body TBC-L32 +4.63 (HELD +5.06, stop). In-scope positive elements compose to <= ~6.5 ms x1 (2-6% of the gap): incremental only. Traffic: S3 3.354 / S4 3.147 B/B (unchecked), first zero-decode compositions under the cap. Destination: closed in every corner except one needing all non-lane families at paper ceiling (refuted as realistic) + a copy length at 0.1-1.3 ns a phrase; F2 open at the bar only (14.1 ns a phrase window). W1 HELD: 39/43 confirmed, 4 out of band, no verdict change | W2 close commit |
| W2-SPI | reconciliation with six independent separator-parse checkpoints (waves/W2/ag-reconcile/STATE.md) | **completed** (wf_ca231cfb-0ad, 8 agents, 0 errors) | no exact net survivor; best complete constructor 393.16 ms x1 (-431.33 checked); count-based closure r x 11.07 ns = 172.13 ms (issue-only counting does not close: chain steps 21.6 Ir); Lean semantics of all six recompiled (4.37.1, standard axioms only), unified; 15 counterexample phenomena, no W2 exactness defect, one harness defect; reopen R1/R2 only, no wave. waves/W2/SPI-CLOSURE.md | SPI close commit |
| W1 | invent -> price -> check -> rank over 8 angles (waves/W1/STATE.md) | **completed** (wf_34934b57-df2, 11 agents, 0 errors) | native lane empty; 22 bodies, best unchecked +1.60 (FWA), checked bodies refuted (b3-nat -4.76, literal B2 -8.40) or STOP; one destination-scale object: the SPI consumer (separator-parse map, 0.0585 m pieces, Q' = id, free-constructor ceiling +61.4 ms x1, unchecked) whose constructor binds (>= max(r, N_frag) cells; -63.6 best). Closures in model/CLOSURES.md; MODEL corrections appended | W1 close commit |
| W0 | foundation: corpora, captures, route map, calibrated model, census | **completed** | captures exact (233 + 119, CRC-checked); map/open-route.md (source-cited); model/MODEL.md frozen (bar 9.80 ms x1 net; destination gap 108.8-130.1 ms x1; E2 cap); census/base.py exact (m 26,567,581; intrinsic bands 2,568/blk = prior D2 replica) | 73cc9678 + W0 close |

## Next actions

1. **SPI closed** (waves/W2/SPI-CLOSURE.md): reconciled with the six independent checkpoints, checked; no exact net
   survivor; scoped lower bounds, counterexample synthesis, preserved mathematics, non-claims recorded. Owner
   instruction: no further wave on interval-dictionary variants.
2. **W3 (not launched; ready on instruction):** copy-length acquisition for the anchored copy-phrase parse (W2 RANKING
   s6 S1; SPI-CLOSURE s9: premise, cost window <= ~6.4-7.7 ns a phrase for the length at the bar, falsifying
   experiment = E1 consumer K, E0 length-facts census, cell-probe bound with l not given), plus the non-SPI seeds
   S2 (independent check of the traffic compositions S3/S4), S3 (HELD reproduction of W2's inventor-only closures),
   S4 (E1 attribution of the distinct residual at matched m). Design notes: W2 RANKING s6-s7.
3. Native lane only for an independently checked body at >= 9.80 ms x1 central (constructor and consumer together;
   WS/traffic credit once). Stop condition: destination-ledger s7 criterion.

## Owner questions (recorded here, not in master's needs_louis: discovery makes no master changes)

- The destination contract's levers, which move the arithmetic more than any in-scope family (destination-ledger s9):
  recycled output is excluded by the campaign instruction ("No recycled buffers"); 2 MiB scratch or 16-64 KiB output
  folios (priced 27.9-47.9 ms x1; R4 +3.8) and SMT first-touch helpers (42.0-53.5; beyond "ten workers"?) are not
  named either way. In-scope work proceeds without them.
