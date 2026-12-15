claim: decoder-composition--interval-rle1-tilecrc-production
by: antigravity
outcome: partial
evidence: [report](../../research/composition-probes/interval-rle1-tilecrc-production/README.md), [protocol](../../research/composition-probes/interval-rle1-tilecrc-production/PROTOCOL.md), [findings](../../research/composition-probes/interval-rle1-tilecrc-production/findings.tsv), [verify](../../research/composition-probes/interval-rle1-tilecrc-production/results/verify.tsv), [i9 plan](../../bench/cooperative/bench-interval-rle1-tilecrc-i9.json)

Transferred #3481's 100%-safe (`#![forbid(unsafe_code)]`) interval-certified pre-tour RLE1 + `#[cold]` 32 KiB L2-hot tile-CRC + zero-copy 16-code register-packed wide-bitmask collective spelling with packed-`u16` evacuation (`EW`) into a clean, zero-TLS, zero-global `OpenCells` candidate on post-#3468 `origin/master` (`9a8eecd7d`), leaving root `src/`, `Cargo.*`, and `bench/workstation-queue.txt` untouched.

Key engineering changes and verified results (2-vCPU Linux VM diagnostic evidence; no physical i9 throughput claim):
- **Clean trait integration & direct-into-`out` sequential fix:** Replaced #3481's TLS/oracle scaffolding with `InverseBwt::supports_post_rle` and `invert_runs_post_rle`, spelling directly into empty `out` on `OpenCells`/`SeqRouted` while leaving `Cells`/`Segmented` untouched (preserving 100% of `trace::tests::ledger_*` invariants). Passed `open::*`, `pooled::*`, `read::*`, `parallel::*`, `rle::*`, `run_fed::*`, `runs::*`, `trace::tests::*`, and new `open::interval_rle_prod_tests::*` unit tests, plus 30/30 corpus×route exact parity (`wikidata`, `text`, `runs`, `pattern`, `records`, `random` × 5 routes × 4 arms) and 6/6 malformed `ErrorKind` parity.
- **Factored 2×2 confirmation on Wikidata ×4 (`838,800,784 B`, full `lto = "fat"`, fresh processes, `os.wait4`):**
  - `pool_lent 2W` (8 rounds): `W` `0.9876 [0.9740, 1.0013]` (7/8), `E` `1.0255 [1.0136, 1.0376]` (0/8 — causal negative alone), **`EW` `0.9778 [0.9661, 0.9896]` (7/8, 1.0011× RSS)**.
  - `pool_lent 4W` (6 rounds, post-#3468 4–7W): `W` `0.9868` (5/6), `E` `1.0205` (0/6), **`EW` `0.9713 [0.9549, 0.9879]` (6/6, user `0.9692`, wall `0.9442`, 1.0007× RSS)**.
  - `whole 4W` (`decode_parallel` contiguous `Vec<u8>`, 6 rounds): **`EW` survives complete contiguous output with 6/6 user-CPU wins (`0.9542 [0.9151, 0.9950]`)**, 5/6 total-CPU wins (`0.9673`), `-7.65%` wall (`0.9235`), `1.0009×` RSS. (At 2W, `decode_parallel` on `9a8eecd7d` still routes to `LazyCells` pending #3402.)
  - `seq 1W` (`BzReader::new`, 6 rounds): direct-into-`out` fix flipped `EW` to **`0.9493 [0.9330, 0.9658]` (6/6, beating `W` `0.9759` by `-2.7%`)**.
  - All 6 guard corpora (`text`, `text_x8`, `runs`, `pattern`, `records`, `random`) across `pool_lent 2W` and `whole 4W` show zero significant regressions for `EW` (and `EW` rescues `W`'s `1.0529` slowdown on `pattern` `pool_lent 2W` back to `1.0158 [0.9928, 1.0394]`).

Next: independent review of the staged `#![forbid(unsafe_code)]` candidate and schema-2 cooperative plan `bench/cooperative/bench-interval-rle1-tilecrc-i9.json` (`10T` unpinned i9, `stock_lent/w_lent/e_lent/ew_lent/stock_whole/ew_whole` across Wikidata ×4 + 5 guard corpora, `16` pairs, `budget_seconds = 1800`) prior to queueing under normal authority behind releases.

incidents: none
