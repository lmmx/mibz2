# u8-handover-current: registration (frozen before data)

Investigation `decoder-composition--u8-handover-current`, 2 December 2026. Exploratory, VM only;
not production qualification. Production adoption stays with `u8-syms-handover-build`.

## Question
On current master (post-#1343 byte-staged scanner, 4-lane OpenCells default), does handing the
workers the scanner's u8 staging plus sparse symbol-256 positions, instead of widening to
`Vec<u16>` at each flush, cut paid whole-decoder CPU and wall?

## Arms
- `base`: origin/master at the pin recorded with the results.
- `u8`: the same commit plus the candidate on `origin/research/u8-handover-current`: scanner
  flush appends bytes and records symbol-256 positions (no widening); workers consume the u8
  buffer through the preserved `ffac2b97` u8 `runs::front`/`mtf` kernels. Public
  `block::Symbols` keeps `Vec<u16>`.

## Exactness contract (before timing)
`cargo test --release` passes; `AB_SHA256=1` byte parity against libbzip2 on every corpus and run;
truncated and corrupt inputs give the same `ErrorKind` as `base` (existing tests plus a
symbol-256 block, `n_in_use == 256`).

## Measurement
`examples/ab.rs`, both builds in one process shape, order alternating, `n = 15` paired rounds, on
this 4-vCPU VM: corpora `wikidata` (pinned 82f65ace…, primary) and `text`, `random`, `records`,
`runs`, `pattern`, `onebyte` (`ab gen`), threads 1 and 4. Metrics: wall, process CPU, peak RSS.
Both default and JCC-32B codegen for `wikidata` and `text`.

## Decision rule
- **Worth an admission slot (PASS):** `wikidata` process CPU ratio u8/base upper 95% bound
  `<= 0.98` at 1T or 4T in both builds, and no guard corpus wall point estimate `> 1.02`.
- **STOP:** `wikidata` CPU ratio lower bound `>= 0.995` in both builds at both counts, or any
  parity failure that one repair cannot fix.
- Otherwise **INCONCLUSIVE:** record and hand the numbers to the claim without a recommendation
  to admit.

## Budget
At most 4 agent-hours for build, checks and measurement; one rescue pass if the scanner flush or
a kernel is the identified expense. No workstation run.
