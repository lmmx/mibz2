# The u8 symbol handover in the default decoder: i9 adoption confirmation (C6 adoption registration)

**Frozen 15 December 2026, before any data of these four panels.** This is an adoption
registration under RULES C6. It gets one independent review by a different agent before
queueing. Its verdict, together with CI's paired bench at the exact integration head, decides
whether the internal `u8` + sparse `pos256` symbol handover (`SymBuf`) replaces the internal
`Vec<u16>` handover in the default decoder.

## Why this run, and why now

The owner's overnight direction of 15 December 2026 (`docs/journal/decisions.md`, #3389)
names `u8-syms-handover-build` at `ffac2b97` as preference 4: reconcile it with the current
decoder, validate it physically and adopt it if it pays. This investigation re-ported it onto
0.5.27 and extended it to the in-memory pool (`../README.md`, attempt 1).

What exists (all on a 4-vCPU VM, exploratory, never production evidence):
- **Instruction work:** callgrind at one thread on pinned Wikidata, −0.53% on both the streaming
  and the in-memory contract (the scanner's flush widening; the worker half removes no work).
- **Paired timing** (registration [`../registration.md`](../registration.md), its frozen rule met):
  streaming Wikidata 4T wall 0.973 [0.951, 0.996], in-memory 4T 0.962 [0.919, 1.007], one-thread
  peak RSS 0.991–0.994 with intervals below 1.
- **The 2 December screens** of the earlier re-port: no paid VM gain; 8W RSS and scanner CPU
  were predicted to matter most at high thread counts, which no VM can show.

What does not exist: any measurement on the target machine. The VM's 4T point is larger than
the instruction saving explains, and cross-binary layout offsets of about 2% per cell are
documented, so the i9 decides. PERFORMANCE-POLICY §2c requires a physical transfer screen before
a change to worker working sets and the scanner merges into the default path.

**Shortest path.** OSF's adoption (#3237, `../../osf-production-port/adopt/ADOPTION.md`) reused
#2663's reviewed adoption harness and frozen rule with only the candidate, base and panel names
changed. This registration does the same again. No new scorer, statistic or threshold is
introduced.

## Pins

- **Candidate** `0bcf0b196ddc83678f5d6b85af3fe4761e4cb4f4`: master `89435dc2` with
  - `build/u8-syms-handover-v2` `facd5b80` applied. Its one conflict with #3047 (the one-thread
    routed reader, `open::SeqRouted`) is resolved by keeping #3047's routing on compact symbols:
    `open::sym_open_compact` counts `bytes.len() + 1`, exactly the `u16` rule's
    `syms.len()` (the end-of-block symbol is implicit in the compact form). The test
    `sym_open_compact_is_sym_open` holds the two rules equal at #3047's own boundaries. `decode`,
    `decode_blocks` and the sequential `BzReader` route through
    `decode_routed_block_compact`;
  - the in-memory pool workers (`src/pooled.rs`, `src/pooled_inc.rs`) and the research
    `pooled-division` live-set probe reading compact symbols;
  - one repair under the research `mtf-fold` feature (`23f79a5c`): the compact fold front reads
    symbol 256 through `pos256`, and the test-only converter mirrors the `u16` loops on a
    synthetic block with no end-of-block symbol;
  - per-site `SAFETY` comments in the compact SIMD kernels (`9a511035`), the compact MTF tests
    from B5's mutation testing (`83de6e5c`), and the research `trace` feature's ledger pricing
    the symbol slot at one byte a symbol (`0bcf0b19`; CI's occupancy check had failed on the
    old two-byte figure).

  It is the production change itself. Public `block::Symbols`, `block::read_item`,
  `block::read_item_with_scratch` and `stream::Scanner::next` are unchanged.

  *Pin history, all before any review or data:* first frozen at `7c1d0326` on master
  `9609e3ae`, then re-pinned for the comment, test and ledger commits (the carry test is
  byte-exact over `src/`), and finally rebased onto master `89435dc2`, because #3047 and #3394
  merged meanwhile. The VM and CI evidence in `../README.md` was measured on the `9609e3ae` base.
- **Baseline** `89435dc27bfd004a79a9740e9a4b1abf148b7b07`: master when frozen (0.5.27 plus
  #3047's routed one-thread reader and #3394's Python handover, the 0.5.28 release candidate's
  decoder). Because 0.5.28 is in §3.5 preflight, this candidate targets the release after it
  (RELEASING §2a: no default-path `src/` merge while a candidate is in preflight).
- Dispatch only at a pin where `adopt.py --carry <pin>` holds (the ready pin is this
  registration's head on `frontier/u8-handover-production`).

## Arms

| arm | executable | decoder |
|---|---|---|
| `mibz2` | `ab` at the dispatched pin (`measure.prepare`) | the candidate's shipped default decoder: in-executable reference and A/A control against `cand` |
| `cand` | [`child.sh`](child.sh): `ab` built from `git archive` of the pin | the candidate's default decoder (`BzReader::new` at 1 thread, `BzReader::parallel` above) |
| `base` | `child.sh`: `ab` built from `git archive` of `89435dc2` | master's default decoder, the same build recipe |

`child.sh` is OSF's (itself #2663's with two review repairs) with `BASE`, its build directory
(`target/u8h-adopt/`) and its log label changed.

## Panels (one corpus each: `verify_grid` requires one output hash per grid)

| recipe | corpus | class | threads | batch / budget |
|---|---|---|---|---|
| `bench-u8h-adopt-i9` | `corpora/wikidata.bz2` | primary | 1, 4, 8, 10, 12 | 600 s / 900 s |
| `bench-u8h-adopt-i9-text` | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` | primary | 1, 4, 8, 10, 12 | 300 s / 450 s |
| `bench-u8h-adopt-i9-runs` | `…/a6b-aos6fp-ship-i9/corpora/runs.bz2` | secondary guard | 1, 8, 12 | 600 s / 450 s |
| `bench-u8h-adopt-i9-pattern` | `…/a6b-aos6fp-ship-i9/corpora/pattern.bz2` | secondary guard | 1, 8, 12 | 600 s / 450 s |

Everything else is the OSF panels' byte for byte apart from investigation, roles, note and the
`child.sh` path: 3 batches of 8 paired rounds, 1 warmup, rotate-and-reverse arm order, unpinned;
`--settle 0 --prespin-ms 100 --sysfs-state`; a 60 s machine settle before each batch; `prepare`
with `--locked`; the same regime keys; purpose `transfer-confirmation`. The panels total 2250 s
within an investigation ceiling of 3600 s.

Coverage limits, stated before data:
- `records`, `random` and `onebyte`, the corpora where symbol 256 occurs (`n_in_use == 256`) and
  where the scanner's saving is largest in instructions (`random` −5.8% in the 2 December
  callgrind), are not pinned files on the workstation. They, and the guards at other thread
  counts, are covered by CI's paired bench at 1, 2 and 4 threads on the integration head and
  later by the release's §3.5 gate.
- The in-memory contract (`BzReader::parallel_in_memory`) is not a panel here. The harness's
  arms run the default streaming decoder, and adding an arm would change the reviewed harness.
  The in-memory reader is measured by the release's in-memory History benchmark; no in-memory
  gain is claimed from this run.
- **Carry test (mechanical):** `python3 research/composition-probes/u8-handover-production/adopt/adopt.py --carry <head>`
  exits 0 iff `<head>`'s `src/`, `Cargo.lock`, `build.rs`, `rust-toolchain.toml` and
  `.cargo/config{,.toml}` are byte-identical to the candidate's, and its `Cargo.toml` is
  identical apart from the `exclude` list. The same test gates the scored bundles' pin and the
  integration head. If it fails at integration, this qualification does not carry: master's
  change is merged into the candidate and a fresh registration is needed.

## Frozen adoption rule ([`adopt.py`](adopt.py))

#2663's rule (`research/composition-probes/a6a-v2-transfer/adopt.py`), imported and not copied,
exactly as OSF's registration states it: per-cell `cand/base` wall, paired by global round within
(corpus, threads), as `geo_ci` (n = 24); a cell is *readable* unless its A/A interval
(`mibz2/cand`) lies wholly outside [0.98, 1.02].

Validity: each bundle passes `verify_bundle` and `verify_grid`; each is the committed plan for its
position (same registration digest and roles); all four name one pin that passes the carry test;
no run errors; output hashes Wikidata `a8830caee5c511a6`, text `fc777964fd9417b8`, runs
`2327458fba6bc7db`, pattern `ef99ff17b498f7af`. Otherwise INVALID, and nothing is concluded.

Verdicts, in this order: **REJECT** (a readable primary cell's wall interval wholly above 1);
**INCONCLUSIVE** (an unreadable primary cell wholly above 1, or fewer than half of either primary
corpus's cells readable; never a pass, and the next step is the smallest justified redesign, never
an unchanged rerun); **NOT-ESTABLISHED** (no readable primary cell wholly below 1); **WEIGH** (a
peak-RSS point above 1.10); **OWNER** (a guard wall point above 1.10); **DEFER** (a guard wall
point in (1.05, 1.10] without a readable primary gain at that thread count at least twice the
loss); **ADOPT** otherwise.

**The i9 alone never adopts.** ADOPT qualifies the candidate for merge only together with CI's
paired bench at the exact integration head passing §2 rules 2–4, green exact-head CI, B5's
requirements for the new and changed `unsafe` kernels (below), a ledger row and the exact-head
merge checks. CPU and peak RSS are reported for every cell; CPU is diagnostic only.

The claim `u8-syms-handover-build` froze a stricter stop test (6T/8T wall ≤ 0.985×, `mibz2-scan`
CPU ≤ 0.970×, 8T Wikidata ×4 peak RSS ≤ 0.975×). This investigation entered through the
decoder-composition programme and does not change or claim that test. Where these panels cover its
cells (Wikidata 8T wall, peak RSS), their values are reported against it as a diagnostic.

## B5 (separate gate, not part of this run)

The candidate adds and changes `unsafe` AVX2 kernels (`runs::front_avx2_u8`,
`mtf::mtf_avx2_compact`, `runs::fold::front_avx2_compact`). B5 requires a written safety argument,
Miri, differential, fuzz and mutation testing, and an adversarial review by an agent other than the
implementer. That evidence goes with the production PR and does not gate this measurement, which
runs only byte-checked decodes of pinned files.

## Before data (cloud container, 15 December; not evidence)

Recorded in [`pre-data.md`](pre-data.md).

## After the verdict

- **ADOPT:** the production PR (this branch) is rebased onto master under the carry condition.
  CI's paired bench runs at its exact head, then B5 and the merge gates; the change joins the
  release after 0.5.28 (0.5.29) with that release's own §3.5 preflight.
- **Any other verdict:** it stands (C2). The handover stays `u16`, and the next step is decided
  from the complete result.
