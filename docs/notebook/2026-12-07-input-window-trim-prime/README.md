# `input-window-rss-trim-rescue`: removing the churn also removes the multi-worker RSS cut

Consolidation contribution, 7 December 2026, on master `02f05bad`. This is diagnostic evidence from the VM only: 4 vCPU Intel Xeon at 2.10 GHz on a shared host, kernel 6.18. It is not a gate, an i9 measurement or a frozen registration.

## Question

Every rescue lever recorded on this card (pooling, chunked output, shared `tt`/output slabs) assumes that #1660's RSS cut and its `pattern/8` churn can be separated. Under that assumption, removing the per-block mmap/munmap lifecycle would keep the memory gain. This record tests the assumption directly with the cheapest possible churn remover.

## Lever

Master's first input chunk is `vec![0u8; 4 << 20]`. glibc maps it and frees it early, which raises its dynamic `M_MMAP_THRESHOLD` to about 4 MiB (29 November mechanism). After that, master's per-block pools are recycled inside the heap. #1660 shrinks the chunk to 512 KiB, so it loses this side effect.

The prime reproduces the side effect. At the start of `BzReader::new` and `BzReader::on`, it allocates one untouched 4 MiB buffer and drops it:

```rust
drop(std::hint::black_box(Vec::<u8>::with_capacity(4 << 20)));
```

The buffer's pages are never touched, so it adds nothing to RSS. Its process-wide allocator effect is the one master already has, so relative to master a host process sees no new effect. It is safe code and needs no `mallopt`. Under allocators with fixed thresholds (musl, macOS) it does nothing.

Arms (`examples/ab`, `cargo build --release`):

| arm | tree | ab sha256 (prefix) |
|---|---|---|
| `base` | master `02f05bad` | `cf240852da5a70c3` |
| `h1660` | master + `7997b311` (#1660's source commit; the one `src/stream.rs` conflict resolved by keeping both `at_end_magic` and the new test module, as on 2 December) | `aa87b591247e0bb5` |
| `h1660p` | `h1660` + the prime: `origin/build/input-window-trim-prime` at `db0ae97d` | `48193297afa97c2d` |

Corpora: `corpora/wikidata.bz2` (sha256 `82f65ace…9915`, as in `bench/wikidata.json`; built from the `bench-data` windows, with `lbzip2`'s cross-check replaced by Python `bz2` because `lbzip2` is not on the VM), plus `ab gen 4` `text.bz2` (`cd4c02f7…`) and `pattern.bz2` (`322d3789…`, as in the earlier audits).

## Mappings (`strace -f -e trace=mmap,munmap`, `pattern`)

| arm | T=4 mmap / munmap | T=8 mmap / munmap |
|---|---:|---:|
| base | 41 / 19 | 53 / 25 |
| h1660 | 74 / 58 | 107 / 90 |
| h1660p | **39 / 18** | **51 / 28** |

The prime restores the base's mapping lifecycle. At 4T it is within the card's +10% diagnostic (clause 6). The 2 December class ledger expected to reach that only through a shared-slab redesign.

## Wall, voluntary switches and peak RSS ([`summary.txt`](summary.txt))

Measured with `docs/notebook/2026-12-02-input-window-rescue-class-ledger/pair.py`: 11 alternating shuffled rounds after one warm run. The table gives medians, with raw rows in the JSON files.

| corpus/T | base RSS | h1660 RSS | h1660p RSS | nvcsw base / h1660 / h1660p |
|---|---:|---:|---:|---:|
| wikidata/1 | 27.2 MiB | 21.0 | **21.1** | 1 / 1 / 1 |
| wikidata/4 | 80.4 | 75.3 | **75.3** | 346 / 355 / 337 |
| wikidata/8 | 52.1 | 42.8 | **52.2** | 449 / 396 / 341 |
| text/4 | 69.7 | 54.3 | **69.7** | 52 / 120 / 59 |
| pattern/4 | 39.6 | 39.1 | 38.5 | 70 / 146 / 80 |
| pattern/8 | 72.0 | 71.6 | 72.2 | 95 / 190 / 126 |

The VM's whole-process wall has an interdecile ratio spread of roughly ±10–20%, so it cannot resolve the effects in question. Its columns are kept in `summary.txt` but support no verdict.

## Finding

The churn and #1660's multi-worker RSS cut are one mechanism. Under the 512 KiB threshold, a released per-block buffer goes back to the kernel between uses. Keeping those buffers resident removes the churn, and with it the RSS saving at text/4 (−22% → 0) and wikidata/8 (−18% → 0). Removing the churn by any route therefore forfeits that part of the gain: the prime, block-level pooling, or a resident shared slab. Only the input-window cut itself survives: wikidata/1 −22% here, 0.491x on the i9, and wikidata/4 −6%.

This refutes the card's founding premise for multi-worker cells ("fixing that churn removes intrinsic work … keep the input-window trim's RSS cut"). Two constructions keep both properties. One returns buffers to the kernel without per-block syscalls, for example `madvise(MADV_FREE)` on a resident pool; that needs unsafe/FFI and B5, and is unpriced. The other admits the trade: a 1W/low-thread memory gain with no churn.

## A concrete candidate this leaves

`h1660p` is a production-shaped memory candidate. It has #1660's 1W primary RSS gain, which is far above the §2 10% bar, and master's mapping lifecycle on every cell. A paired physical screen under PERFORMANCE-POLICY §2c can judge whether it carries any primary wall loss and whether `pattern/8` returns to base. That needs a current exact candidate/base, the claim's frozen stop_test clauses, and ordinary admission. Nothing here is a wall measurement.
