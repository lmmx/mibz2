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
| W1 | invent -> price -> check -> rank over 8 angles (waves/W1/STATE.md) | running (wf_34934b57-df2) | - | - |
| W0 | foundation: corpora, captures, route map, calibrated model, census | **completed** | captures exact (233 + 119, CRC-checked); map/open-route.md (source-cited); model/MODEL.md frozen (bar 9.80 ms x1 net; destination gap 108.8-130.1 ms x1; E2 cap); census/base.py exact (m 26,567,581; intrinsic bands 2,568/blk = prior D2 replica) | 73cc9678 + W0 close |

## Next actions

1. W1: invent, price, check, rank (waves/W1/). Inputs: model/MODEL.md (frozen), map/open-route.md,
   census/out/base-*.tsv, model/inputs/ (prior STOPs and prices).
2. After W1: commit + tools/checkpoint.sh; record verdicts here and in LOG.md.
