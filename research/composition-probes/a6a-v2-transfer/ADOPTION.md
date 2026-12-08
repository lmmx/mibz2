# default-a5a6a-fast-build: i9 transfer confirmation (C6 adoption registration)

**Frozen 7 December 2026, before any data of these four panels.** This is an adoption
registration under RULES C6. Its verdict, together with CI's paired bench at the exact integration
head, decides whether the guarded A6a V2 becomes the default decoder's A6a. It gets one
independent review by a different agent before queueing.

**Why a confirmation.** The screen in [README.md](README.md) returned GAIN at `16bdcc0c`
(readback `frontier/deltas/2026-12-07-default-a5a6a-v2-i9-screen-readback.md`): Wikidata wall
0.921–0.963 at 4–12 threads, text neutral, no harm. That screen was registered as comparative
development, so it makes no adoption claim. CI's paired bench at 1, 2 and 4 threads shows no
primary loss, but it also shows no primary gain beyond noise (Wikidata 4T −1.8% (−3.9%, +0.4%)).
RULES C3 keeps target-machine viability apart from adoption through CI. C1 and C6 require a
registration for an adoption decision outside §2's CI venue. LIFECYCLE §6 routes a
`transfer-confirmation` result to C6 adoption. This registration asks, as a fresh experiment frozen
before data, whether the standing PERFORMANCE-POLICY §2 rule applied on the target machine accepts
the change. It is a declared confirmation of a positive screen, not a retry of a failed gate
(OPERATIONS: a deliberate repeat to confirm an effect is fine, said in a delta). The screen's
frozen verdict stands unchanged.

## Panels (one corpus each: `verify_grid` requires one output hash per grid)

| recipe | corpus | class | threads | batch / budget |
|---|---|---|---|---|
| `bench-a6a-v2-adopt-i9` | `corpora/wikidata.bz2` | primary | 1, 4, 8, 10, 12 | 600 s / 900 s |
| `bench-a6a-v2-adopt-i9-text` | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` | primary | 1, 4, 8, 10, 12 | 300 s / 450 s |
| `bench-a6a-v2-adopt-i9-runs` | `…/a6b-aos6fp-ship-i9/corpora/runs.bz2` | secondary guard | 1, 8 | 600 s / 450 s |
| `bench-a6a-v2-adopt-i9-pattern` | `…/a6b-aos6fp-ship-i9/corpora/pattern.bz2` | secondary guard | 1, 8 | 600 s / 450 s |

Everything else is the screen's registration unchanged:
- arms `mibz2` (the dispatched `ab`, an A/A against `cand`), `cand` and `base`, through the same `child.sh`;
- pins: candidate `698f6532`, baseline `5beac1cf`;
- 3 batches of 8 paired rounds, 1 warmup, unpinned;
- the same args, settle and regime;
- purpose `transfer-confirmation`.

The guard panels allow 600 s per batch so that a panel taking the two `child.sh` builds in its
first warmup cannot overrun. The investigation budget stays at 3600 s: the screen spent 339 s and
these panels register 2250 s.

Coverage limits, stated before data:
- `records`, `random` and `onebyte` are not pinned files on the workstation, and the guards run
  only at 1 and 8 threads. Those corpora, and the guards at other counts, are covered only by
  CI's paired bench at 1, 2 and 4 threads.
- Master has moved past `5beac1cf` by feature-gated research code only (#2668, #2669). The
  integrated head will differ from the measured pins. This qualification carries to it only if
  the default build's inputs are unchanged: `src/`, `Cargo.toml` and `Cargo.lock` outside
  feature-gated research modules, checked at merge.

## Frozen adoption rule (`adopt.py`)

The per-cell statistic is `cand/base` wall, paired by global round within (corpus, threads), as
`geo_ci` (n = 24). A cell is *readable* when its A/A interval (`mibz2/cand`) lies within
[0.98, 1.02].

Validity:
- Each bundle passes `verify_bundle` and `verify_grid`.
- Each bundle is the committed plan for its position: same registration digest and roles.
- No run errors.
- Expected hashes: Wikidata `a8830caee5c511a6`, text `fc777964fd9417b8`, runs
  `2327458fba6bc7db`, pattern `ef99ff17b498f7af`.

Otherwise INVALID, and nothing is concluded.

Verdicts, checked in this order:

1. **REJECT** if any readable primary cell's wall interval lies wholly above 1 (§2 rule 2).
2. **INCONCLUSIVE** in either of two cases:
   - an *unreadable* primary cell's wall interval lies wholly above 1, so a loss cannot be ruled
     out;
   - for either primary corpus, fewer than half of its cells are readable.

   INCONCLUSIVE is not a pass. The next step is the smallest justified redesign, never an
   unchanged rerun.
3. **NOT-ESTABLISHED** if no readable primary cell's wall interval lies wholly below 1
   (§2 rule 1).
4. **WEIGH** if any cell's peak-RSS point estimate exceeds 1.10. It is not accepted by rule; the
   integrating author weighs it under §2 rule 4 and records the reasoning.
5. **OWNER** if any guard's wall point estimate exceeds 1.10 (§2 rule 3: Louis's sign-off).
6. **DEFER** if a guard's wall point estimate is in (1.05, 1.10] without a readable primary gain
   at that thread count at least twice the loss. It is not accepted by rule (§2 rule 3).
7. **ADOPT** otherwise. Guard losses up to 5% are listed in the PR (§2 rule 3).

**The i9 alone never adopts.** ADOPT qualifies #2663 for merge only together with CI's paired
bench at the exact integration head passing §2 rules 2–4: no primary loss beyond noise, secondary
losses within §2 rule 3 and memory within §2 rule 4. That head also needs green exact-head CI, a
ledger row and the exact-head merge checks. Any later change to the candidate's default-build
inputs voids the qualification. CPU and peak RSS are reported for every cell; CPU is diagnostic
only.

Score: `python3 research/composition-probes/a6a-v2-transfer/adopt.py WIKI TEXT RUNS PATTERN`
(final bundles in that order).
