# OSF as the default decoder's Open construction: i9 adoption confirmation (C6 adoption registration)

**Frozen 13 December 2026, before any data of these four panels; amended before any data after
independent review 6321854696 (see [Review amendments](#review-amendments-before-data)).** This is an adoption
registration under RULES C6, and it gets one independent review by a different agent before
queueing. Its verdict, together with CI's paired bench at the exact integration head, decides
whether `out-scratch-flat` (OSF: #3200's out-scratch flat spelling and out-tail paged tour, ported
to `src/` by #3237) becomes part of the default decoder.

## Why this run, and why now

The owner's direction of 13 December 2026 (`docs/journal/decisions.md`, "release completion as
one campaign") asks for the **shortest legitimate production-validation path for OutScratchFlat
against the shipped decoder**, after #3246, in preference to further variants.

What exists:
- **Two physical replications inside the research pool:** `bench-pshl-flat-tour-i9` (#3213) and
  `bench-osf-pshl-composed` (#3246). The second ran #3237's compiled `src/` port: Wikidata ×4 at
  10 threads, 0.8582 [0.8457, 0.8708] against PSHL, 12/12 wins, DRAM −11.4%, peak RSS 0.992.
  PSHL is the `pooled-division` research pool, not the shipped decoder.
- **Reviewed code:** #3237 (reviews 6321035637, 6321171870, 6321185018 SOUND after the
  exactness repair). No `unsafe`.

What doesn't exist: any measurement of OSF in the **shipped default decoder** (`BzReader`, with no
research features) against master, or any text measurement. OSF changes worker working sets,
layout and output assembly, so PERFORMANCE-POLICY §2c requires a physical transfer screen before
it merges into the default path. CI's 4-vCPU bench cannot show the 6–20-thread behaviour that the
pool runs measured.

**Shortest path.** #2663 adopted the A6a V2 with a screen followed by this confirmation. Here the
pool replications already serve as the screen, so this run goes straight to the confirmation,
using #2663's reviewed adoption harness and frozen rule unchanged. Only the candidate, the base and
the panel names differ. No new scorer, statistic or threshold is introduced.

## Pins

- **Candidate** `a3b9f3e2a0c1d1c9ad08c7eab0dbb99d2b4af525`: master `b29a2686` with `default = ["out-scratch-flat"]` in
  `Cargo.toml` (and that feature's comment), one white-box test statistic gated under the feature
  (`src/open/endpoint.rs`, `redesigned_matches_wide_and_spirals_and_zero_strips`: under the
  feature the wide path's construction is OSF's, which keeps none of the stock dictionary
  statistics; the output assertions stay), and a CI step testing the stock construction with
  `--no-default-features`. It is the production change itself. The test and CI changes build
  nothing into the measured decoder.
- **Baseline** `b29a26864d673576e2fb406e9ed7c48aa4d46307`: master when frozen, the shipped
  default decoder (0.5.24's decoder plus feature-gated research only).
- Dispatch only at a pin where `adopt.py --carry <pin>` holds (decoder inputs equal the candidate's;
  below) (the ready pin is this registration's head on `research/osf-adopt`).

## Arms

| arm | executable | decoder |
|---|---|---|
| `mibz2` | `ab` at the dispatched pin (`measure.prepare`) | the candidate's shipped default decoder: in-executable reference and A/A control against `cand` |
| `cand` | [`child.sh`](child.sh): `ab` built from `git archive` of the pin | the candidate's default decoder (`BzReader::new` at 1 thread, `BzReader::parallel` above), OSF on |
| `base` | `child.sh`: `ab` built from `git archive` of `b29a2686` | master's shipped default decoder, the same build recipe |

`child.sh` is #2663's `a6a-v2-transfer/child.sh` with `BASE` and its log label changed, and two
review repairs: it builds under the repository's `target/osf-adopt/` (the only place a housed run
may write), and it wipes an arm's target directory when it rebuilds (so `git archive`'s commit-time
file stamps can't make cargo reuse a stale build).

## Panels (one corpus each: `verify_grid` requires one output hash per grid)

| recipe | corpus | class | threads | batch / budget |
|---|---|---|---|---|
| `bench-osf-adopt-i9` | `corpora/wikidata.bz2` | primary | 1, 4, 8, 10, 12 | 600 s / 900 s |
| `bench-osf-adopt-i9-text` | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` | primary | 1, 4, 8, 10, 12 | 300 s / 450 s |
| `bench-osf-adopt-i9-runs` | `…/a6b-aos6fp-ship-i9/corpora/runs.bz2` | secondary guard | 1, 8, 12 | 600 s / 450 s |
| `bench-osf-adopt-i9-pattern` | `…/a6b-aos6fp-ship-i9/corpora/pattern.bz2` | secondary guard | 1, 8, 12 | 600 s / 450 s |

The rest is the same as #2663's adoption panels, byte for byte apart from investigation, roles,
note, the `child.sh` path and the guards' added 12 threads (OSF acts mostly at high thread counts,
and CI's bench covers guards only up to 4):
- 3 batches of 8 paired rounds, 1 warmup, rotate-and-reverse arm order, unpinned;
- `--settle 0 --prespin-ms 100 --sysfs-state`, a 60 s machine settle before each batch;
- `prepare` with `--locked`;
- the same regime keys;
- purpose `transfer-confirmation`.

The registered panels total 2250 s within an investigation ceiling of 3600 s.

Coverage limits, stated before data:
- `records`, `random` and `onebyte` are not pinned files on the workstation, and the guards run
  only at 1, 8 and 12 threads. Those corpora, and the guards at other counts, are covered only by
  CI's paired bench at 1, 2 and 4 threads on the integration head (and later by the release's
  §3.5 gate).
- **Carry test (mechanical):** `python3 research/composition-probes/osf-production-port/adopt/adopt.py --carry <head>`
  exits 0 iff `<head>`'s `src/`, `Cargo.lock`, `build.rs`, `rust-toolchain.toml` and
  `.cargo/config{,.toml}` are
  byte-identical to the candidate's, and its `Cargo.toml` is identical apart from the `exclude`
  list. The same test gates the scored bundles' pin and the integration head. If it fails at
  integration, this qualification does not carry: master's change is merged into the candidate and
  a fresh registration is needed. No judgement of which differences matter is made.

## Frozen adoption rule ([`adopt.py`](adopt.py))

This is #2663's rule (`a6a-v2-transfer/adopt.py`), imported and not copied, so the code that
decides is the reviewed code. The per-cell statistic is `cand/base` wall, paired by global round
within (corpus, threads), as `geo_ci` (n = 24). A cell is *readable* unless its A/A interval
(`mibz2/cand`) lies wholly outside [0.98, 1.02], that is, unless its lower bound is above 1.02 or
its upper bound below 0.98 (the imported code's test; #2663's Wikidata 12T, A/A [0.9993, 1.0627],
was readable under it).

Validity:
- Each bundle passes `verify_bundle` and `verify_grid`.
- Each bundle is the committed plan for its position: same registration digest and roles.
- All four bundles name one pin, and it passes the carry test against the candidate.
- No run errors.
- Expected output hashes: Wikidata `a8830caee5c511a6`, text `fc777964fd9417b8`, runs
  `2327458fba6bc7db`, pattern `ef99ff17b498f7af`.

Otherwise INVALID, and nothing is concluded.

Verdicts, checked in this order:

1. **REJECT** if any readable primary cell's wall interval lies wholly above 1 (§2 rule 2).
2. **INCONCLUSIVE** in either of two cases:
   - an unreadable primary cell's wall interval lies wholly above 1;
   - for either primary corpus, fewer than half of its cells are readable.

   INCONCLUSIVE is not a pass. The next step is the smallest justified redesign, never an
   unchanged rerun.
3. **NOT-ESTABLISHED** if no readable primary cell's wall interval lies wholly below 1
   (§2 rule 1).
4. **WEIGH** if any cell's peak-RSS point estimate exceeds 1.10. It is not accepted by rule; the
   integrating author weighs it under §2 rule 4 and records the reasoning.
5. **OWNER** if any guard's wall point estimate exceeds 1.10 (§2 rule 3: Louis's sign-off).
6. **DEFER** if a guard's wall point estimate is in (1.05, 1.10] without a readable primary gain
   at that thread count at least twice the loss.
7. **ADOPT** otherwise. Guard losses up to 5% are listed in the PR.

**The i9 alone never adopts.** ADOPT qualifies the candidate for merge only together with:
- CI's paired bench at the exact integration head passing §2 rules 2–4;
- green exact-head CI;
- a ledger row;
- the exact-head merge checks.

CPU and peak RSS are reported for every cell; CPU is diagnostic only. Score:
`python3 research/composition-probes/osf-production-port/adopt/adopt.py WIKI TEXT RUNS PATTERN`
(final bundles in that order).

## Before data (cloud container, 13 December; not evidence)

Recorded in [`pre-data.md`](pre-data.md).

## After the verdict

- **ADOPT:** the production PR (`research/osf-adopt`, candidate commit first) is rebased onto master
  under the carry condition above. CI's paired bench runs at its exact head, then the merge gates.
  The release follows RELEASING (§3.5 preflight at the release candidate; not waived).
- **Any other verdict:** it stands (C2). The default stays stock, and the next step is decided from
  the complete result: a trade-off assessment under §2a, a bounded rescue, or defer.

## Review amendments (before data)

Independent review 6321854696 (NOT FIT TO QUEUE at `0bd62a70`) found eight items. All were
addressed before any data, and the candidate was re-pinned:

- **D1** The candidate failed CI's `--features a6b-endpoint-redesign --lib open::`: a white-box
  statistic compared the redesign with OSF's construction. That statistic is gated under the
  feature, the output assertions are kept, and every `cargo` command of `test.yml` was run on the
  new candidate (pre-data.md).
- **D2** The scorer now requires one common pin across the four bundles that passes the carry test.
- **D3** `child.sh` builds under `target/osf-adopt/`.
- **D4** The carry condition is the mechanical test above and includes `rust-toolchain.toml`.
- **D5** The prose readability rule now matches the code.
- **D6** The guards gain 12 threads.
- **D7** `child.sh` wipes an arm's target when it rebuilds.
- **D8** The production change adds a CI step, `cargo test --release --no-default-features --lib`
  and clippy, so the stock construction keeps full test coverage. Changing the default also changes
  what the research features build on: `compact-flat` is inert unless `--no-default-features` is
  given (OSF takes precedence), and `pooled-division` and `a6b-endpoint-redesign` builds now include
  OSF. Those features are research, and none ships.

Follow-up review 6322024260 (FIT TO QUEUE at `750c274b`) raised two non-blocking points, applied as
the one targeted correction:
- **N1** CI's redesign step also runs with `--no-default-features`, so its dictionary statistics
  are still compared against the stock construction.
- **N2** The carry paths include `.cargo/config.toml` and `.cargo/config` (build flags). Neither
  file exists, so no result changes.
