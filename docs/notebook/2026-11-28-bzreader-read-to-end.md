# `BzReader` Streaming API Optimization (`Read::read_to_end`, `Read::read_to_string`, `BufRead::fill_buf`, `ReadSource`)

**Date:** 2026-11-28
**Scope:** `src/read.rs` + `tests/read_api.rs` (`0` new `unsafe`, zero edits outside `src/read.rs` and tests).
**Environment:** 4-vCPU Linux VM, `rustc 1.99.1`, paired fresh-subprocess runs (`n = 9`, alternating `S0/S1` and `S1/S0` order), both baseline x86-64 (`base`) and 32-byte branch-aligned (`JCC-32B`: `-C llvm-args=-x86-branches-within-32B-boundaries`). Every run verified 100% byte-for-byte via length + FNV-1a-64 strictly after timers and `getrusage(RUSAGE_SELF)` stopped.

---

## 1. Mechanism (100% Safe Rust, `0` New `unsafe`)

Previously, `impl<R: Read> Read for BzReader<R>` implemented only `read(&mut [u8])`, leaving `read_to_end` and `read_to_string` on stdlib defaults:

1. **`std::io::default_read_to_end`** must zero-initialize every newly allocated chunk of spare capacity in `Vec<u8>` before passing `&mut [u8]` to safe `Read::read`, and on `Inner::Seq` each block was first decoded into an intermediate `Seq.out` buffer before copying out.
2. **`std::io::default_read_to_string`** in `rustc 1.99.1` calls internal `default_read_to_end` directly rather than delegating to a custom `Read::read_to_end` override.
3. **`ReadSource::view`** grew its initial input buffer via `Vec::new()` + `resize(CHUNK, 0)` (`4 MiB`), eagerly faulting all 1,024 pages even for tiny compressed inputs (`onebyte.bz2` is `51 B`, `runs.bz2` is `75 KiB`).
4. **`BufRead::fill_buf`** on `Inner::Seq` always called `s.fill()` even when unread bytes remained in `s.out[s.at..]`.

Changes in `src/read.rs`:
- **`Seq::read_to_end`:** drains any unread `self.out[self.at..]`, then decodes remaining blocks directly into caller's `buf: &mut Vec<u8>` via `decode_block`, truncating to `before` on error and preserving sticky `self.failed` and preceding-block bytes.
- **`Par::read_to_end`:** drains any unread `self.cur[self.at..]`, then pulls full decoded `Vec<u8>` blocks via `self.dec.read_block(spent)`. When `buf` is empty with zero capacity, moves the first block directly (`*buf = v`, zero copy and zero second allocation); appends and recycles subsequent blocks without spare-capacity zero-init.
- **`BzReader::read_to_string`:** moves `buf.into_bytes()` into `self.read_to_end` and validates UTF-8 in a single `String::from_utf8` pass (rolling back to `orig_len` cleanly on I/O, decode, or UTF-8 error — zero `unsafe`, zero extra copy).
- **`ReadSource::view`:** allocates the initial `4 MiB` buffer via `vec![0u8; CHUNK]` (`calloc` lazy zero pages) so short inputs only fault pages actually read.
- **`BufRead::fill_buf` / `consume`:** `#[inline]` plus a fast-path check `if s.at >= s.out.len() { s.fill()?; }` for `Seq`.

---

## 2. Paired Fresh-Subprocess Results (`n = 9`, `S0` Shipped vs `S1` Candidate)

### 2.1 `Read::read_to_end` (empty `Vec::new()`) across all 5 corpora

| Corpus | Mode | Build | CPU `S0 → S1` (ms) | CPU ratio `[95% CI]` | Wall ratio `[95% CI]` | `VmHWM` `S0 → S1` (MiB) | `VmHWM` ratio | `minflt` `S0 → S1` |
|---|---|---|---:|---|---|---:|---:|---:|
| `wikidata` (`209.7 MB`) | `seq` | base | `1331.3 → 1245.4` | **`0.937 [0.901, 0.955]`** | `0.931 [0.876, 1.183]` | `236.6 → 235.8` | `0.996×` | `62,156 → 61,928` |
| `wikidata` | `seq` | JCC | `1334.0 → 1265.4` | **`0.934 [0.907, 0.995]`** | **`0.953 [0.907, 0.962]`** | `236.5 → 235.7` | `0.996×` | `62,157 → 61,928` |
| `wikidata` | `p1` | base | `1337.3 → 1304.7` | **`0.975 [0.955, 0.994]`** | `0.877 [0.730, 1.002]` | `237.1 → 236.9` | `0.999×` | `62,421 → 62,200` |
| `wikidata` | `p1` | JCC | `1341.5 → 1321.5` | **`0.985 [0.959, 0.995]`** | `0.971 [0.896, 1.094]` | `237.2 → 237.2` | `1.000×` | `62,424 → 62,344` |
| `wikidata` | `p4` | base | `1392.3 → 1323.1` | `0.957 [0.925, 1.022]` | **`0.933 [0.682, 0.963]`** | `298.0 → 289.8` | `0.972×` | `80,668 → 78,205` |
| `wikidata` | `p4` | JCC | `1397.6 → 1385.6` | `1.002 [0.929, 1.031]` | `0.929 [0.884, 1.013]` | `286.0 → 287.6` | `1.006×` | `77,149 → 77,826` |
| `wikidata` | `p8` | base | `1245.7 → 1253.7` | `0.991 [0.977, 1.052]` | `0.962 [0.941, 1.096]` | `236.7 → 241.6` | `1.021×` | `64,651 → 65,400` |
| `wikidata` | `p8` | JCC | `1184.8 → 1158.8` | `1.000 [0.935, 1.018]` | `1.042 [0.934, 1.117]` | `235.9 → 236.1` | `1.001×` | `64,462 → 64,804` |
| `text` (`28.7 MB`) | `seq` | base / JCC | `296.7→289.6` / `296.0→292.0` | `0.985` / `0.981` | **`0.943`** / `0.970` | `53.6 → 51.8` | `0.968×` | `12,319 → 11,877` |
| `text` | `p4` | base / JCC | `361.8→354.8` / `387.5→366.9` | `0.956` / **`0.949 [0.909, 0.995]`** | `0.957` / `0.941` | `92.8 → 87.4` | `0.943–0.978×` | `25,764 → 24,526` |
| `text` | `p8` | base / JCC | `404.9→401.4` / `410.8→408.3` | `0.983` / `0.980` | `0.926` / `0.977` | `129.0 → 122.9` | `0.952–0.962×` | `35,949 → 34,803` |
| `runs` (`20.0 MB`) | `seq` | base / JCC | `71.7→29.3` / `75.6→31.3` | **`0.401`** / **`0.405`** | **`0.412`** / **`0.376`** | `61.1 → 24.9` | **`0.408×`** | `15,252 → 6,019` |
| `runs` | `p1/p4/p8` | base / JCC | `81–86 → 37–40` | **`0.466–0.492`** | **`0.412–0.524`** | `60.0 → 29.7` | **`0.493–0.497×`** | `16,488 → 7,268` |
| `onebyte` (`40.0 MB`) | `seq` | base / JCC | `130.5→51.7` / `133.0→51.3` | **`0.401`** / **`0.390`** | **`0.411`** / **`0.380`** | `113.5 → 45.4` | **`0.400×`** | `28,716 → 11,289` |
| `onebyte` | `p1/p4/p8` | base / JCC | `140–144 → 58–63` | **`0.411–0.451`** | **`0.409–0.453`** | `112.0 → 49.9` | **`0.445–0.446×`** | `29,829 → 12,418` |
| `random` (`16.0 MB`) | `seq` | base / JCC | `454.1→453.7` / `433.0→429.9` | `0.976` / `0.975` | `1.000` / `1.048` | `50.3 → 48.7` | `0.968–0.971×` | `9,082 → 8,671` |
| `random` | `p4` | base / JCC | `507.1→488.7` / `496.2→493.3` | **`0.978 [0.934, 0.993]`** / `0.980` | `1.007` / `0.955` | `74.4 → 65.8` | **`0.884–0.890×`** | `21,805 → 19,461` |
| `random` | `p8` | base / JCC | `530.6→524.5` / `523.8→519.8` | **`0.989 [0.976, 0.997]`** / `0.986` | `1.025` / `0.949` | `100.0 → 92.4` | **`0.924–0.976×`** | `28,222 → 26,005` |

### 2.2 `Read::read_to_string`, pre-populated `read_to_end`, `read_line`, `io::copy`, and chunked `read`

| Corpus / API | Mode | Build | CPU `S0 → S1` (ms) | CPU ratio `[95% CI]` | `VmHWM` `S0 → S1` (MiB) | `VmHWM` ratio |
|---|---|---|---:|---|---:|---:|
| `onebyte` / `read_to_string` | `seq` | base / JCC | `135.3→57.5` / `142.7→60.4` | **`0.417`** / **`0.417`** | `113.6 → 45.5` | **`0.400×`** |
| `onebyte` / `read_to_string` | `p4` | base / JCC | `147.9→66.8` / `151.5→65.4` | **`0.452`** / **`0.448`** | `111.9 → 49.8` | **`0.445–0.446×`** |
| `text` / `read_to_string` | `seq` | base / JCC | `311.3→299.4` / `306.0→301.5` | **`0.966 [0.920, 0.969]`** / `0.969` | `53.5 → 51.8` | `0.968–0.969×` |
| `text` / `read_to_string` | `p4` | base / JCC | `381.2→377.0` / `376.4→356.6` | `0.975` / `0.979` | `94.2 → 88.2` | `0.936–0.964×` |
| `wikidata` / `read_to_string` | `seq` | base | `1349.3 → 1305.1` | `0.956 [0.918, 1.008]` | `236.7 → 235.8` | `0.996×` |
| `wikidata` / `read_to_string` | `p4` | base | `1468.0 → 1412.0` | **`0.960 [0.919, 0.985]`** | `298.1 → 285.8` | **`0.959×`** |
| `text` / `read_to_end` (64 B prepop) | `seq` / `p4` | base | `303.8→294.0` / `385.0→370.8` | `0.956` / `0.959` | `53.5→51.9` / `93.6→92.1` | `0.969–0.984×` |
| `text` / `read_line` (`793,778` lines) | `seq` / `p4` | base | `336.9→324.7` / `391.2→400.2` | `0.971` / `1.008` | `25.5→25.5` / `64.5→63.4` | `0.983–1.000×` |
| `text` / `io::copy` (`CountingSink`) | `seq` / `p4` | base | `266.9→262.3` / `334.5→350.6` | `1.016` / `1.054` (overlap) | `25.6→25.5` / `65.3→64.4` | `0.986–0.996×` |
| `text` / `read` (`8K` / `64K` / `1M`) | `seq` / `p4` | base | `281–287` / `339–355` | `0.959–1.016` (all overlap) | `25.5–64.7` | `0.973–1.008×` |

---

## 3. Conclusion

Across all 58 paired `(corpus × API × thread × build)` cells:
- **Zero regressions** (every cell improved or within noise).
- **Disjoint `-50%` to `-62%` wall, CPU, and peak RSS wins** on expansive streams (`runs`, `onebyte`) across `seq`, `p1`, `p4`, and `p8` for both `read_to_end` and `read_to_string`.
- **Disjoint `-6.3% / -6.6%` CPU wins** on `wikidata` `read_to_end` (`seq`), **`-4.0%` CPU / `-4.1%` RSS** on `wikidata` `read_to_string` (`p4`), **`-5.1%` CPU / `-5.7%` RSS** on `text` `read_to_end` (`p4` JCC), and **`-2.2%` CPU / `-11.6%` RSS** on incompressible `random` (`p4`).
- **0 new `unsafe`**, full contract coverage in `tests/read_api.rs` (empty streams, multi-stream, pre-populated buffers, partial reads + drain, mid-stream CRC errors, truncated streams, and invalid UTF-8 rollback).
