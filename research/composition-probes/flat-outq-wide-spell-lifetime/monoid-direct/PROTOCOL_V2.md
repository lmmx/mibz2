# Prospective Rescue Protocol (v2): Universal-Length Strictly-Inert Word Monoid (`monoid_sd_v2`)

**Investigation:** `decoder-composition--flat-outq-wide-spell-lifetime` (PR #3503 follow-up)
**Status:** Prospective pre-data registration for rescue attempt `v2`, following the honest **HOLD** on `v1` (`PROTOCOL.md`, frozen at `47b93b4b4`).

## 1. Preserved v1 Verdict and Root-Cause Diagnosis

`v1` (`monoid`, `monoid_sd`) passed 100% of topology (`0-3`), library (`284/284` tests), differential, malformed, guard, and structural witness gates (`932/932` deferred Open blocks, `838,790,648` raw bytes bypassing `buf.pre`, `-12.0 MiB` RSS, `-37.9%` Callgrind `D1mw`, `-44.6%` `DLmr`), but **FAILED** the frozen timing gate (**HOLD**):
- `monoid_sd / stock` on Grid 1 (Wikidata ×4, 10W emulated route, 8 paired rounds): API `1.6581 [1.5415, 1.7835]` (0/8), CPU `1.6426 [1.5332, 1.7597]` (User `1.7994`).
- Deterministic Callgrind on `w00.bz2` (37 Wikidata blocks) isolated the exact cause: `monoid_project` consumed **`355.27M Ir` (56.02% of all instructions!)**, `22.25M Dw` (stack spills from `#[inline(always)] step_word_slow`), and `+96.6% Bcm`, while the rest of `monoid_sd` (`278.87M Ir`) beat `stock` (`324.84M Ir`) by `-14.15% Ir` and `-55% Dw`.
- Root cause: `classify_slice` restricted `STRICTLY_INERT` to `len <= 16`, marking every `LONG` word (`> 15 B`, ~83.5% of output bytes across 7.77M repeated occurrences) as `META_COMPLEX` and re-scanning those bytes scalar byte-by-byte hundreds of times. Meanwhile, 81.3% of codes are 1-byte literals (`w < 256`), failing the `v1` 4-wide inert check 99.7% of the time.

## 2. Distinct Rescue Mechanism (`v2`, `#![forbid(unsafe_code)]`)

1. **Universal-length `u32` word classification (`build_word_meta`):** Classify **all** dictionary words — including `LONG` words (`len` up to `900,000`) — once per block into `u32` (`bits 0..8 = last_byte`, `bits 8..28 = exact len`, `bit 31 = META_COMPLEX`). Unique `LONG` words (~50 KiB/block) are scanned once at seal time instead of re-scanning ~700 MB across occurrences.
2. **Outlined `#[cold] #[inline(never)] step_word_slow`:** Eliminates the 312-byte stack frame and 22M `Dw` spills in `monoid_project`.
3. **Zero-table-load `< 256` literal fast path:** Handles the 81.3% single-byte literal codes directly from `w < 256` without indexing `word_meta`.

## 3. Matched Arms, Pre-Timing Gates, and Frozen Decision Rule

- **Arms:** `stock`, `spell` (`#3567` `B3_movups`), `project` (`#3503` relocation control), `monoid_sd_v2` (100% safe `v2` monoid + `SelfDesc16` direct-to-`dst` + fast handoff).
- **Pre-timing gates:** Exact `0-3` topology pass, `monoid_tour_v2` exhaustive binary word-partition & adversarial seam tests (`cargo test`), 100% differential/malformed/guard SHA-256 & `ErrorKind` parity, structural witness verifying `slow_codes` drops from `7.77M` to `< 0.5%` and `buf_pre_bytes_written == 35,580`, and deterministic Callgrind on `w00.bz2`.
- **Frozen Grids (under ONE exclusive `MIBZ2_HEAVY_LOCK` acquisition, `taskset -c 0-3`):**
  * Grid 1v2: Wikidata ×4 (`service` 10W), 8 rotated/reversed paired rounds × 4 arms = 32 timed calls (+ 4 warmup).
  * Grid 2v2: Wikidata ×1 (`native` 4T), 4 paired rounds × 4 arms = 16 timed calls (+ 4 warmup).
  * Grid 3v2: Guard corpora (`text-x8`, `runs`, `records`, `random`, `service` 10W), 4 paired rounds × 3 arms (`stock`, `spell`, `monoid_sd_v2`) = 48 timed calls.
- **Frozen Decision Rule:** Identical to `PROTOCOL.md` §6 (`ADVANCE-TO-I9-CANDIDATE` requires `monoid_sd_v2 / stock` API `<= 0.95` with 95% CI hi `< 1.00`, `monoid_sd_v2 / spell` API `< 0.97` with 95% CI hi `< 1.00`, `monoid_sd_v2 / project` API `< 1.00`, CPU `<= 0.95` vs stock, RSS `<= 1.02`, native CPU `<= 1.02`, no established guard regression `> 1.03`; otherwise **HOLD**).
