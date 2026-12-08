# Investigation record (append-only)

`decoder-composition--forward-slot4-parity-rescue-i9`, acquired 2026-12-04 19:28Z by
claude-code (session `22bd96205012`), drawing on
`decoder-composition--forward-slot4-text-rescue-compose@5953fec9` (#2488) and
`forward-slot4-i9-transfer-run@948f3983` (the REGRESSES physical screen). Owner direction of
4 December 2026 (decisions PR #2500): physical experimentation on the existing native runner
does not wait for Podman housing.

## 2026-12-04 — attempt 1: registration and VM functional smoke

- Frozen before data: [REGISTRATION.md](REGISTRATION.md); four schema-2 plans
  `bench/cooperative/bench-fwd-slot4-parity-{text,wikidata,runs,pattern}.json`;
  `roles.candidate = 948f39835d8b012445a9f9bf18f9cb52df514702` (master; `src/` and both
  research kernel directories unchanged at the pin).
- Why a research-branch `ab`: the schema-2 `measure` path runs only `examples/ab.rs` arms built
  by `cargo build --release --example ab`; the rescue kernels live in a research crate that
  depends on `mibz2`, so they enter `ab` as dev-dependencies (a dev-dependency cycle cargo
  permits) at a pin that is never merged. Why four plans: `verify_grid` admits one output hash
  per plan. Why committed corpora: only `corpora/wikidata.bz2` persists on the workstation and
  the cooperative path has no corpus-preparation step; `ab gen DIR 4` output (2.4 MB for
  text, runs, pattern) is byte-identical to the original screen's frozen manifest.
- VM smoke (4 vCPU shared VM; **not evidence**): text plan with 2 batches × 6 rounds and a 3 s
  settle ran through `prepare_batch`, `measure_batch`, `verify_grid` (192 samples, one output
  hash including libbzip2's) and `score.py`; every cell INVALID on the A/A rule (VM noise, A/A
  intervals 0.92–1.11), as the rule intends. Scorer unit tests: 7 pass.
- First pin 2d0ef098 failed CI's `cargo fmt --all --check` (it formats path dev-dependencies;
  three pre-existing openlf files were not rustfmt-clean). Superseded before any data by a pin
  carrying `cargo fmt` of those files; checked: with whitespace and trailing commas removed,
  `lanes_lf_decoupled.rs` and `open_lf.rs` hash equal to master's; `main.rs` (the openlf binary,
  not linked into `ab`) differs only by braces around one closure body. Plans' notes and the
  registration were corrected accordingly, before data. 2d0ef098 is never signalled.
- Signalled at ed523be4 (green, exact-head review 6196095352; queue rows #2509; ready tags via
  run-signal dispatch under the standing authorisation). The native runner started text at
  20:16Z and interleaved all four; final evidence for every plan by about 20:40Z.

## 2026-12-04 — attempt 1 readback; variant V1 registered

- Frozen verdict **INVALID** for both candidates (wikidata/4 A/A [0.9675, 1.0815]); all
  digests, plans and grids verified; full readings in [READBACK.md](READBACK.md). Original
  harm reproduced on text and runs; R2 text-neutral, R1 ~1% residual at 1/4T; Wikidata gain
  kept at 1/8/10T by both; pattern win kept by R2 only. Effort 540 s of 3900 s.
- V1 registered before its data (REGISTRATION.md §7): `bench-fwd-slot4-parity-wikidata4`
  (4T, 3 × 40 rounds) and `bench-fwd-slot4-parity-text14` (1/4T, 3 × 50 rounds), 1200 s,
  same ab build, original arm dropped. Cumulative registered 5100 s of the 7200 s ceiling.

## 2026-12-05 — variant V1 run and read; investigation complete

- Lease lapsed overnight during a usage-limit interruption; re-acquired (session
  `9555a36c64d5`) before any consequential action. The `check` job's failure at 0edc948c was
  the PR body's missing `Claim:` line, fixed and re-run green; exact-head review 6201370047;
  queue #2514 retired the four read rows and queued V1; consumed ready tags cleared.
- V1 read (READBACK.md): all cells valid. R2 TRANSFERS on the original screen's terms; R1
  TRANSFERS WITH A BOUNDED TEXT COST (0.7% at text/4). Effort 647 s; total 1187 s of 7200 s.
- Disposition: the investigation's question is answered; no further variant is justified
  inside its scope (the open items — 12T shape, records/random RSS — belong to a port
  assessment, not to this transfer screen). Root harness changes are dropped from the PR;
  the pins ed523be4 and 0edc948c stay reachable through the evidence receipts and this
  branch's history.
