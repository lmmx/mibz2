# The shipped Open route of `decode_parallel`: a source-cited map

**Pin.** Source at origin/master `29ce1ebc829a` (0.5.38 + #4027). The campaign branch commit
`73cc9678993` changes no file under `src/`, `examples/`, `tests/` or `Cargo.toml` (checked by
`git diff --stat 29ce1ebc HEAD`), so every `file:line` below holds at both. The build is the
default features on x86-64 with AVX2, BMI2, LZCNT, POPCNT and PCLMUL. The setting is
`decode_parallel(data, 10)` on the i9-10900K cell (10 physical cores, SMT, unrestricted
affinity, no quota), writing fresh contiguous output.

**Conventions.**
- Plain text is read from the source.
- *(inferred)* marks a claim I derived and did not read directly.
- Counts use these symbols:

| symbol | meaning |
|---|---|
| `n` | block rows (≤ 900,000) |
| `S` | Huffman symbols of the block |
| `r` | maximal runs of the last column L |
| `T` | thin runs (≤ 16 rows) |
| `ns` | thick strips (runs of more than 16 rows, after the primary-row split) |
| `m` | retained rows |
| `N0` | initial arena nodes |
| `St` | elimination steps |
| `Nf` | final nodes |
| `B` | bands |
| `D` | dictionary codes |
| `Lw` | LONG code visits |
| `P` | chase pages |

The typical values in the last column of each table are the means over the 233 Open blocks of
Wikidata ×1, taken from `research/cost-map/results/block-costs.tsv` and
`docs/journal/2026-11-24-wikidata-block-census/census.tsv`. They are reproduced in §11.

---

## 0. The ten facts a pricing agent most needs

1. **One work buffer per worker.** `s.rle` holds `max_len + 16 + 512 KiB` bytes (1,424,304 for
   level 9). Its head holds the u16 rank queues: 2 KiB chunks of 1,008 ranks, about 0.23–0.4 MB
   live *(inferred)*. Past the used chunks it holds the elimination's flat word tape (≤ 512 KiB;
   141 KB written per block on average). It is zero-filled once per worker per call, by
   `Vec::resize` *(inferred: std semantics)*.
2. **The MTF front writes no run records and runs no Pass 1.** Per maximal run it does:
   - tzcnt/blsr over a literal bitmap;
   - a 2-XMM MTF update (4 table loads, 4 `pshufb`, 2 `por` for an index below 32);
   - a `bzhi` run length;
   - then either one 32-byte AVX2 store of 16 iota ranks into the byte's queue (thin run), or
     three u32 stores for a strip.
3. **`edges` is one `Vec<u32>` of `max(17·ns + 12, m)` words.** It holds, in order over time:
   - strips (3 words each) and image (2 words each);
   - the Narrow arena (4 words a node, 16-bit link halves);
   - a 4 KiB long-word dedup table;
   - finally the `m` links, 4 B each (255–906 KiB on Wikidata).
4. **Elimination runs `St` steps (about 11.5k a block).** Lane state stays in registers. A step
   splices 16-bit links (about 6–10 arena loads and stores) and concatenates two words on the tape
   when both are non-empty: two 32 B loads and two 32 B stores if both are ≤ 32 B, otherwise
   `put_cold_bm8`. That is about 7.1k joins and 141 KB a block.
5. **The seal writes one `Band(u64)` per band (`B` ≈ 3.55k).**
   - A short word (1–15 tape bytes) gets a new 16 B slot and a 1 B length, with **no dedup**.
   - A word of ≥ 16 tape bytes is copied to `spelling` and deduplicated through a 1,024-entry
     hash.
   - Dictionary `D` ≈ 256 + 1,125 + ≤ 459 ≈ 1.8k codes *(inferred from the band classes)*.
6. **Wiring writes all `m` links**, `edges[x] = code << bits | target`, from the queues. On the
   Program route this is the **scalar** branch-minimised filler (`wire_fwd_edges_aa`), not the
   AVX2 masked-store wiring, because it also collects RLE1 metadata.
7. **RLE1 is not a pass on this route.** `edited_length` finds every RLE1 count byte by binary
   search on the retained rows: 52 hits a block on average, refused at ≥ 4,096. It edits those
   rows' dictionary words, so spelling directly emits post-RLE1 bytes.
8. **The chase.**
   - Anchors: 96 of them, evenly spaced in retained-rank (row-order) space from the primary row's
     rank, each temporarily replaced by a sentinel self-loop.
   - Lanes: 12 lanes take 32 hops per quantum. A hop is 5 instructions: shift, u16 store to a
     stack batch, mask, and one **dependent** 4 B load from the 255–906 KiB link table.
   - Output: each quantum copies 64 B to a page tape (`Buffer::pre`, `(m/256 + 98) × 512` B).
   - Cost: about 1.32 turns per hop.
   - **No byte offsets are computed.** The chase emits only u16 codes, chained per segment.
9. **Emit runs sequentially per block, in segment order**, straight into the fresh destination.
   - Per code: u16 load, `widths[w]` load, an unconditional 16 B copy from `slots[w]`, and
     `d += len`.
   - LONG codes (about 7.3k a block, 6.4% of codes, about 86% of bytes) take a bounds check and
     `copy_long_avx2_bl64`.
   - Each completed 32 KiB tile is CRC'd with PCLMUL while hot.
   - The output pages are first-touched here: about 220 faults of 4 KiB per block *(inferred:
     900 kB / 4 KiB)*.
10. **Caps and refusals.**

    | cap | limit |
    |---|---|
    | strips (Narrow links) | `ns ≤ 21,844` |
    | codes (`stop`) | `D ≤ 32,767` at 17 bits, `D ≤ 16,383` at 18 bits |
    | retained rows | `m ≥ 256` |
    | page tape | `(m/256 + 98) · 512 ≤ n` |
    | word tape | ≤ 512 KiB |
    | literals | ≤ 16% of `max_len` |
    | admission | `1/64 ≤ r/n < 0.21` |
    | dense blocks (`0.10 ≤ r/n`) | `m ≤ min(256,000, 0.27·n)`, `ns ≤ 16,384` |

    A refused block re-runs the MTF front with records and tries again (§7). A decode error, CRC
    mismatch, panic or invalid stream walk makes the whole call fall back to production, which
    decodes the entire input again.

---

## 1. Call level: from `decode_parallel` to a block job

| step | where | what |
|---|---|---|
| entry | `src/lib.rs:1409` `decode_parallel` | calls `decode_parallel_direct` (`src/lib.rs:1423`). On `None` it calls `decode_parallel_shaped` (`src/lib.rs:1430`, the StreamDecoder production route) |
| cell gate | `src/parallel.rs:3980` `whole_output_workers_here` → `src/parallel.rs:3969` `whole_output_workers` | refused if a plan is forced, the general kernels (AVX2 + CLMUL) are missing, or there is a CPU quota. Then needs `shared_cores && threads ≥ phys && phys ≥ DIRECT_FROM_CORES (=8, src/parallel.rs:3907)` (`:3974`). Returns `min(threads, phys)`, which is **10 on the i9** |
| attempt | `src/placed/contiguous/budget.rs:54` `attempt_budget(data, workers, MAX_OUTPUT = 1 GiB)` → `attempt_with` (`:106`) | see below |
| magic scan | `src/placed/contiguous.rs:40` `candidates` | each of `workers` scoped threads runs `find_blocks` over 64 KiB stripes (AVX2 stride-2 kernel, feature `atlas-magic-avx2`). Refused at > `MAX_BLOCKS = 16,384` (`:26`) |
| budget | `budget.rs:11` `budget` | per candidate block: `charge = min(PER_BLOCK·level/9, span·{4 or 24})`, with `PER_BLOCK = 1 MiB` (`contiguous.rs:35`). Capacity is capped at `24 × data.len()`. Workers are limited to 8 if compressed bits exceed weighted rows, else to `MAX_WORKERS = 10` (`contiguous.rs:24`). Wikidata: 10 *(inferred: eof bits < Σ rows)* |
| destination | `budget.rs:64` `demand_zero::try_zeroed(capacity)` (`src/demand_zero.rs:6`, `alloc_zeroed`) | **lazily zeroed**: untouched pages cost nothing until first write (in emit, §6). It falls back to a 1 GiB reservation if the estimate cannot be reserved |
| decoders | `contiguous.rs:501` `Decode::new` + `budget.rs:118` `resize_with(shape.workers, Decoder::default)` | **a fresh `Decoder` per worker per call**. All per-worker scratch is allocated and grown within the call (§3) |
| epoch | `contiguous.rs:525` `epoch` | `std::thread::scope`. The primary runs on the caller, 9 are spawned. Each runs `Pool::worker` under `catch_unwind` (`:535`). A panic or `None` sets `failed`, so the attempt returns `None` |
| scheduling | `contiguous.rs:351` `Pool::take` | a ready **finish** of the front block takes precedence. Otherwise plan block `next` if `next − front < window = workers × WINDOW_PER_WORKER (4) = 40` (`src/placed.rs:44`). A finish takes `dst = tail[..plan.len]`. If `plan.len > tail.len()` it sets `need`, the epoch joins and the destination grows (`budget.rs:160` `reserve_past`, `:179` `grow_toward`) |
| worker | `contiguous.rs:381` `Pool::worker` | `Work::Plan(i, buf)` calls `decoder.plan(...)` (§2), which fills a `Buffer`. `Work::Finish(buf, dst, stored)` calls `buf.finish(dst, k)? != stored`, returning `None` on mismatch (`:401`). Finished buffers go to `st.free` and are recycled within the call |
| validation | `contiguous.rs:414` `valid` | after the last epoch: walks every planned block's bit range in order, checks magics, levels and `plan.end`, reads the stream-end item and checks the combined stream CRC. A false magic or an extra candidate invalidates the attempt |
| close | `budget.rs:151-152` | `dst.truncate(at); dst.shrink_to_fit()` |
| refusal | `src/lib.rs:1409-1413` | `None` anywhere means production re-decodes the whole input and returns the exact bytes or the exact error |

Per call, each worker plans about 93 blocks of Wikidata ×4 *(inferred: 932 full blocks /
10 workers)*. The window allows up to 40 blocks planned ahead, each holding a `Buffer` (§3:
`pre` page tape + Program dictionary) until its in-order finish *(inferred: up to about 50 live
Buffers)*.

---

## 2. Per-block pipeline of the direct route, in order

`Decoder::plan` is at `src/placed/contiguous.rs:118-240`. The direct route is the branch at
`:147-170`.

### 2.1 Huffman → compact symbols

`block::read_item_compact_with_scratch` (`src/block.rs:709`), called at `contiguous.rs:127` on
`item_window(data, bit)` (a 64 MiB window).

- **Output.** `CompactSymbols` (`block.rs:111`):
  - `crc`, `orig_ptr`, `seq_to_unseq: [u8; 256]`, `eob`, `max_len = 100,000·level`;
  - `syms: SymBuf` (`block.rs:32`).
- **`SymBuf`.** `bytes: Vec<u8>` has **1 B per symbol**: RUNA = 0, RUNB = 1, a literal = MTF
  index + 1 (≥ 2), EOB implicit. `pos256: Vec<u32>` holds the positions of symbol 256 (a 255
  placeholder sits in `bytes`).
- **Sizes.** `S` bytes, about 107k a block. Capacity is reserved to
  `MAX_SYMS = 18,002 × 50 = 900,100` (`block.rs:20`, `:731`), allocated once per worker; there is
  no zero-fill (`reserve`).
- **Scratch.** `ScanScratch` (`block.rs:153`): 72 KiB of selector runs, six Huffman tables of
  about 7 KiB, a 1 KiB staging chunk and 2 KiB of patches; once per worker.
- **Refusals.**
  - Decode errors → `.ok()?` → `None`, which fails the attempt.
  - `br.overran()` → `None` (`contiguous.rs:137`).
  - Bad origPtr: `orig_ptr > 10 + max_len` is an error at parse (`block.rs:578`).

### 2.2 Route gates (cheap, before any pass)

| check | where | effect |
|---|---|---|
| `s.inverse.reads_runs() && runs::takes_runs_compact(&b)` | `contiguous.rs:147`; `src/runs.rs:77` → `takes_runs_slice` (`runs.rs:96`) | false → column route (§7). Needs `len < 2^24` and `4·len ≤ 3·max_len`, and a run-symbol share ≥ 1/32 (≥ 1/8 when `len > max_len/2`) on a sample of 64 windows of 64 symbols |
| `b.max_len ≥ 65,536` | `contiguous.rs:149` | false → records route |
| `runs::ranks::admits` | `src/runs/ranks.rs:65` | false → records route. Needs: AVX2 and runtime BMI2, LZCNT, POPCNT; `0 < max_len ≤ 900,000`; `S·25 ≥ max_len` (`MIN_SHARE = 25`, `ranks.rs:19`); no symbol 256; `open::sym_open_compact` (`(S+1)·100 < max_len·32`, `src/open.rs:3003`); `seq_is_injective` (`runs.rs:967`) |

The tiny non-Open blocks of Wikidata (n ≤ 1,185) fail `S·25 ≥ max_len` here *(inferred)*.

### 2.3 Front ranks: bitmaps and the fused MTF/RLE2 split (`runs::ranks`)

`try_front` (`ranks.rs:84`) → `attempt` (`:190`) → `bitmaps` (`:222`) then `front` (`:287`).

**`bitmaps`** (`ranks.rs:222-276`), AVX2. Per 64 symbols: 2 × 32 B loads, 4 `cmpeq`, 4
`movemask`, 2 u64 stores.
- `lit[w]` bit = symbol > 1 (a literal).
- `one[w]` bit = symbol ≠ 0 (everything but RUNA), plus a sentinel bit after the last symbol.
- Both get three trailing zero words.
- Sizes: `S/64 + 3` u64 each, about 13.4 KB each.
- Refusal: `literals = popcount(lit)`; refuse if `literals·100 > max_len·16` (`MAX_LITERALS = 16`,
  `:25`; check at `:201`).
- Refusal: `too_many_strips` (`:105`): the limit is `DENSE_STRIPS = 16,384` if
  `literals·10 ≥ max_len`, else `NARROW_STRIPS = 21,844`. It is counted from the bitmaps by
  `strip_runs` (`:128`) only when `S − literals ≥ 4·limit`.

**`front`** (`ranks.rs:287-574`). Setup per block:

- `dst = s.rle` is resized to `max_len + 16 + SPARE`, where `SPARE = 256·2·STRIDE = 524,288`
  (`:31`), so 1,424,304 B at level 9 (`:341-342`). **Zero-filled only when it grows**, i.e. once
  per worker per call.
- `strips` reserve: `3·(max_len/17 + 4)` u32 (about 635 KB reserved, only `12·ns` B touched).
- `in_out = dst.len()/(2·STRIDE)` = 695 chunks (`:353`).
- `queues.begin(in_out, EPOCHS = 900,000/65,536 + 1 = 14)` (`src/open/outq.rs:111`):
  - `next: Vec<u32>` is resized to 695 links (filled with `NONE` on growth);
  - `cuts: Vec<[u32; 256]>` is resized to 14 rows. `finish` (`outq.rs:130`) truncates it to the
    epochs used, so each block re-zeroes about `(14 − epochs) × 1 KiB` *(inferred)*.
- MTF state: the first 32 list entries are in two XMM registers `f0`/`f1`, and the other 224 bytes
  are an aligned stack array (`:316-330`).

Main loop (`:506-555`). Per **literal** (tzcnt/blsr over `lit`, `seek!` at `:481`):
- **MTF update.** For a symbol < 33: four 16 B loads from `STEPS[s−1]` (`runs.rs:531`), four
  `pshufb`, two `por` (`ranks.rs:524-533`). Deeper: `runs::second` (`runs.rs:541`), shifting
  seven 32 B rows of the tail.
- **Run length in O(1).** Within one bitmap word: `bzhi(after, t2) >> tz`, which equals
  `2^L + Σ_j one_j 2^j` (bijective base 2, with the literal's own row). Across words: `count!`
  (`:497`), an unaligned u64 read of `one` plus `bzhi`. The run-digit span must be ≤ 22 (`:453`,
  `:544`), and the first literal must sit at symbol ≤ 21 (`:509`).
- **`emit!`** (`:445`), one per maximal L run (`r` per block):
  - `total ≤ 16` → `queue!` (`:378`): **one 32 B AVX2 store** of `low + iota16`. These are the
    low 16 bits of the global retained counter, 16 ranks written whatever the run's width. Then
    `cur += w` and `low += w`.
    - On reaching the chunk end (`cur + w > end`): take a new chunk. Refuse if
      `chunks == in_out` (`:393`). Link `next[]`, store the remainder.
    - On `low` overflowing 2^16 (an epoch): write 256 `cuts` entries. Refuse at `epoch == 14`
      (`:419`).
  - `total > 16` → `strip!` (`:430`): three u32 stores `[from, thin_before, width<<8 | byte]`, plus
    `thick[a]++`, `thick_rows[a] += w` and `strip_rows += w`.
    - Refuse if the strip list is full (`:434`).
    - Refuse if `from + total > max_len` (`:453`).
    - **Primary-row split:** if `p ∈ [from, from+w)`, emit strip `[from, p)`, queue `p` as a thin
      run of 1 (`mark` = its retained rank), then strip `(p, from+w)` (`:460-476`).
- **End checks.** `m = epoch<<16 | low`, `n = m + strip_rows`; refuse if `n > max_len || p ≥ n`
  (`:556-559`).
- **Outputs into `Ranks`** (`ranks.rs:39`):
  - `thin[a]` = retained rows with L byte `a`;
  - `rows[a]` = all rows with L byte `a` (so `starts(rows)` is the C array);
  - `thick[a]` = strips of byte `a`;
  - `m`, `n`, `mark` (the retained rank of p), `runs`.
- **Return value.** The records-equivalent `literals + [open run] − strip_runs + Σ ceil(w/127)`
  (`:575-576`), i.e. what the records front would have written.

**Admission after the front** (`ranks.rs:94-97`):
- `cap = OpenCells::cap(records, n, p)?` (`src/open.rs:2408`);
- accept iff `m > 0 && m ≤ cap.m && ns ≤ cap.strips`;
- `cap` itself:
  - `None` if `n == 0 || n > 900,000 || p ≥ n`;
  - if `lazy_counts_admit` (`src/cells_lazy.rs:28`: `20·r < 3·n && 64·r ≥ n`): `Cap::NONE` when
    `10·r < n`, else `Cap::dense(n)`;
  - else if `64·r ≥ n && 100·r < 21·n`: `Cap::dense(n)`;
  - else `None`.
- `Cap::dense(n) = {m ≤ min(256,000, 0.27·n), ns ≤ 16,384}` (`open.rs:2368`).
- Then `n ≥ 65,536` is required (`contiguous.rs:151`).

Per-run work (read): one tzcnt/blsr, one MTF update, one `bzhi` (+ shift), then either one 32 B
store plus about 4 scalar updates, or three u32 stores plus three table updates. Every symbol
also costs one 1-byte bitmap-pass share.

### 2.4 Construction from ranks: `Kernel::construct_ranks`

`OpenCellsOf::try_program_ranks` (`open.rs:3814`) sets `rle_meta.enabled = true`, calls
`construct_ranks` (`open.rs:744-808`), clears `enabled`, then `Program::capture` (§2.6).

1. `ns = strips.len()/3`. `if self.wide(ns)` → `None` (`src/open/endpoint.rs:638`: `3·ns + 3 >
   65,536`, i.e. `ns > 21,844`).
2. `need = max(5·ns + 4·(3·ns + 3), m)` words. `edges` is resized only if shorter, **zero-filled
   on growth** (per worker, to its largest block).
3. `edges[..3ns] = r.strips` (a memcpy of `12·ns` B).
4. Clear `tiles`, `bands`, `spelling` (and `reserve(48 KiB)`), `offsets`, `extra`;
   `predecessor = None`; `rle_meta.first = starts(r.rows)` (the C array, `open.rs:567`).
5. `tape = heads.free_offset(STRIDE) = used_chunks × 2,048` bytes into `s.rle` (`outq.rs:154`).
   The flat tape is `s.rle[tape..]`.
6. `induced_rank_edges(ns, n, m, thin, thick, stats, &mut out[tape..])?`
   (`src/open/endpoint/out_scratch_flat.rs:455`, §2.4a–d). Then `stats.bands = bands.len()`.
7. `bits = max(1, ceil(log2 m))`: **17 for 65,537 ≤ m ≤ 131,072** and **18 up to 262,144**.
   Refuse if `lens.len() − 1 > u32::MAX >> bits` or `!lanes::fits(false, lens.len(), m, bits)`
   (`src/open/lanes.rs:52`: `m ≥ 256` and `lens.len() − 1 ≤ (u32::MAX>>1) >> bits`).
8. `wire_fwd_edges::<CHUNK, STRIDE>(...)` (§2.5). Returns `(stats, mark, bits)`.

#### 2.4a Tape: `FlatSlice` (`out_scratch_flat.rs:45-130`)

- **Space.** The dead tail of the work buffer: `limit = min(len − 32, FLAT_SPACE = 512 KiB)`
  (`:32`, `:53`). Refuse (`None`) if `limit < 4,096`.
- **Initialisation.** Only `v[..256] = 0..255`; `stop = 256`. **No zero-fill** of the rest.
- **Word id.** `(min(len, 8191) << 19) | offset`. A word of ≥ 8,191 bytes keeps a 4-byte length
  prefix before its offset (`FLAT_ESC = 8191`, `:34`, `get` `:70`).
- **Atom.** `flat_atom(c) = 1<<19 | c` is the one-byte word `c` at offset `c` (`:37`).
- **`put(x, y)`** (`:88`): an empty side returns the other; otherwise it appends the
  concatenation at `stop`, with two 16 B copies when both are ≤ 16, else `copy_within`.
  Overflow sets `failed`, and the construction refuses later.

#### 2.4b Arena build: `retained::rank_nodes_from_edges` (`out_scratch_flat/retained.rs:59`)

Called from `out_scratch_flat.rs:531`.

- **Layout.**
  - `hdr_words = 5·ns`: `edges[0..3ns]` holds strips and `edges[3ns..5ns]` the image.
  - The arena is `edges[5ns..]`, `L = Narrow`, with **4 u32 per node**:
    `[side-0 prev|next<<16, side-1 prev|next<<16, width, word]`.
- **Domain nodes, in L (row) order.** Gaps (runs of retained rows between strips, word 0) and
  strips (word `flat_atom(byte)`). Each strip's `(base[c] + thin_before, id)` goes into
  `image[2·write[c]]`.
- **Image gaps.** Built from successive retained-rank differences in byte order, then six scalar
  closure writes.
- **`ret_start[257]`.** With `collect_meta`, `Starts::before` fills `rle_meta.ret_start[a]`, the
  retained rank of byte `a`'s first F row; `ret_start[256] = m`.
- **Asserts** (panics are caught at the epoch):
  - `from ≥ x`, `from + w ≤ n`;
  - rank monotone and ≤ `m`;
  - image id in `1..=domain_end`;
  - `domain_end < last < most`.
- **Returns** `(nodes = last + 1, widest)`, giving `N0` ≈ 7.7k a block
  (`stats.open_nodes = nodes − 1`).

#### 2.4c Elimination (`WordIET`): `eliminate_narrow_bm8_avx2` (`out_scratch_flat.rs:2065-2195`)

- **Dispatch** (`:636-705`):
  - `spirals = widest > CERTIFIED_WIDTH (32,768, endpoint.rs:107)` → `eliminate::<true>`
    (`:1706`, spiral contraction by squaring, `SPIRAL_RULES = 41`).
  - Otherwise `eliminate_plain` (`:1768`) → `eliminate_narrow_bm8_avx2`, when the caller's
    `Kernels::avx2` and `Kernels::detect().avx2` both hold. That is `kernel_hit!(ElimBm8)`; the
    route test asserts it on every Open block (`tests/kernel_routes.rs:193`).
- **State.** The side-0 tail `x`, the side-1 tail `y`, their widths `aw`/`bw` and their words
  `wx`/`wy`, all in registers. `left = n`.
- **Each step.** `w = min(aw, bw)`; `left −= w`; `St += 1`. A step outside `1..=left` panics via
  `step_out_of_range` (`:2620`), which is caught.
  - **x == y (self-close).** Pop both. 0 on Wikidata.
  - **Word join.** `wx == 0 → wy`, `wy == 0 → wx`. Otherwise, if both are ≤ 32 B and
    `stop + m + n ≤ limit`: two 32 B loads, then two 32 B stores at `stop` (loads before stores).
    Otherwise `put_cold_bm8` (`:2688`): escape-length prefix, overflow → `failed`, disjointness
    check → `copy_avx2_no_memmove`, else the safe `put_cold` (`:2634`).
  - **`aw < bw` (bottom wins, Type 0).** Unlink `x` from side 0's tail, insert it after `y` on
    side 0, set width and word; `bw −= aw`. About 8 arena loads/stores.
  - **`aw > bw` (top wins, Type 1).** Symmetric on side 1.
  - **`aw == bw` (equal).** `x` takes `y`'s place on side 0; `y` leaves both lists.
- **Exit.** Sentinel `prev` writes; `left ≠ 0` without failure → panic.
- **Then** `assign_bottom(m)` (`:1449`): a two-ended walk over side 1 that writes each surviving
  node's **bottom coordinate** (its first retained source rank, in `[0, m)`) into word 1,
  overwriting the side-1 link after reading it.
- **Checked conservation** (stage docs, §10): `Σ w = n`, `steps = self + bot + top + eq`,
  `self + eq = N0 − Nf`.

#### 2.4d Seal: bands and dictionary (`out_scratch_flat.rs:710-872`)

- **Long-dedup table.** `LONG_TABLE = 1,024` u32 (4 KiB) is placed in the dead header
  (`edges[0..1024]`, or the arena tail if the header is shorter) and **zero-filled every block**
  (`:713-723`).
- **`begin_inline_reset(2048 if n ≥ 65,536)`** (`:132`). `inline16: Vec<[u8; 16]>` and
  `lens: Vec<u8>` are cleared. If their capacity is below 2,048 they reserve 2,048 entries
  (32 KiB + 2 KiB). They are then resized to the **256 literal entries** (`slot[0] = byte`,
  `len = 1`), so about 4.3 KB is written per block.
- **Loop.** For byte `a` in 0..256, `k` walks byte `a`'s retained-target range
  `[k, k + thin[a])`. It runs along the final nodes in side-0 order:
  - `width = min(end − k, node_width − in_node)`; `dst = bottom + in_node`;
    `(p, wlen) = tape.get(node_word)`.
  - `raw_mass += width·(wlen + 1)` (the mass check, §2.6).
  - `wlen == 0` → `code = a` (a literal: no dictionary entry).
  - `1 ≤ wlen < 16` → **new** `inline16` entry `[tape bytes, a]` and `lens = wlen + 1`.
    **No dedup.** With metadata on it also pushes a `SuffixBand` when the word ends in `a`
    (`max_j` 2–4), and an `InteriorBand` when the SWAR test
    `swar_u128_has_interior_quartet` (`interval_rle.rs:97`) finds an interior `bbbb`.
  - `wlen ≥ 16` (LONG) → append `tape bytes + a` to `spelling`, then `long_hash` (`:147`,
    3 × u64 reads) into the 1,024 table.
    - On a hit with equal bytes: truncate, and reuse the code and its flags.
    - Otherwise: new code, `long_slot(start, end)` (`open.rs:3209`: 4 B start + 4 B end in the
      16 B slot), `lens = LONG (0xFF)` and `scan_long_word_flags` (a 13-byte-stride SWAR scan).
      With metadata on, only codes < 65,536 are entered in the table.
    - Suffix and interior bands are pushed from the flags.
  - **`bands.push(Band::new(k + width, dst, code))`** (`open.rs:82`: `end:20 | dst:20 << 20 |
    code:24 << 40`).
  - `assert!(width > 0)`; `assert_eq!(id, 0)` at the end. On success `rle_meta.valid = true`
    (`:870`).
- **Result.** `cursors[a]` is the first band of byte `a`.
- **Band counts.** `B` ≈ 3,553 a block = node starts 3,502.6 + bucket splits 50.5
  (`research/cost-map/README.md`, "Bands"). By tape word length (the cost probe's
  `record_band(wlen ≥ 16, 0 < wlen < 16)`, `research/cost-map/patch_wt.py:324`):
  - 1,124.5 short bands (each a new inline code);
  - 458.7 long bands (before dedup);
  - about 1,970 one-byte bands *(inferred: the remainder)*.
  - The census `words` mean of 1,583.1 equals short + long, 1,583.2.
- **Dictionary size** *(inferred)*: `D = lens.len() ≈ 256 + 1,125 + (≤ 459 distinct long) +
  RLE1 edits` ≈ 1.8k. The inline slots plus lens average 27.5 KiB (stage docs).

#### Failure modes inside 2.4

- `induced_rank_edges` returns `None` if `wide`, if the tape cannot be created (`limit < 4,096`),
  or if `tape.failed`. On `None` it clears `bands`, `spelling` and `rle_meta`.
- An assert failure panics (caught).

### 2.5 Wiring: `wire_fwd_edges` → `wire_fwd_edges_aa` (`open.rs:1984`, `:2254`)

- **Path selection.** `collect_aa = rle_meta.enabled && rle_meta.valid && !wide` is true on this
  route (`open.rs:1996`). So with `wire-branchless` on, it takes `wire_fwd_edges_aa`, **not**
  `wire_fwd_edges_plain_avx2` (`:2187`, masked AVX2 stores; that one serves the non-Program
  routes).
- **Loop.** For byte `a`: `ReaderOf::new(out, spill, heads, a)` (`outq.rs:1143`) is a cursor over
  `a`'s queue chunks in `s.rle`. For each band of `a`:
  - `span = end − k`;
  - `queue.wire(&mut edges[dst..dst+span], code << bits)` (`outq.rs:1155`).
  - The fast path is `fill_fwd_overlap_branchless` (`outq.rs:753`): spans ≥ 8 use an 8-wide loop
    plus an overlapped tail; 4–7 use two 4-wide; 1–3 use three clamped stores. Each element is
    `hi | u16 rank`, where `hi = code << bits | epoch << 16`.
  - On a chunk refill: `wire_fwd_slow` (`outq.rs:1006`) → `cursor_refill` follows `next[]` and
    the epoch `cuts`.
  - Then, if `lo1 < hi1` (byte `a` has rows in `J(a,1)`), it reads `edges[dst]` and
    `edges[dst+span−1]`. If the band's targets intersect
    `J(a,1) = [ret_start[a], ret_start[a+1])`, it pushes
    `AaBand{dst, span, y_first, y_last}` (`interval_rle.rs:23`).
  - `aa_band_starts[257]` is filled.
- **Work.** `m` u32 stores (about 456 KB) of `edges[0..m]`, every one written exactly once
  *(inferred from the permutation property)*. About 2·m bytes of queue reads (about 228 KB),
  `B` band iterations, `B` pairs of read-backs.
- **Who reads the OutQ16 queues.** On this route, the only reader of the queue *contents* is
  `wire_fwd_edges_aa` (`open.rs:2273`, the sole `ReaderOf` on the path). The other `ReaderOf`
  sites are on other routes or behind other features:

  | site | path |
  |---|---|
  | `open.rs:2031` | generic and wide wiring |
  | `open.rs:2204`, `:2238` | plain AVX2 and plain wiring |
  | `open.rs:1965` | XOR wiring, settled routes |
  | `out_scratch_flat.rs:1328`, `:1381` | `atlas-fused-seal-wire`, off by default |
  | `outq.rs:125` | tests |

  Before wiring, the construction reads only queue *metadata*: `heads.used_chunks`, through
  `free_offset`, which places the tape (`open.rs:751`, `:779`). The arena build and elimination
  read `edges[..3ns]` (the strips copied from `Ranks.strips`) and the `thin`/`thick`/`rows`
  tables. The seal reads `thin[a]` counts, the arena and the tape, never the queues. The queue
  bytes are therefore written once by the front and read once by wiring. The chase and
  `edited_length` read only `edges[..m]` and the dictionary.

### 2.6 Capture: `Program::capture` (`src/open/out_tail_tour/program.rs:50-97`)

1. Refuse if `m < N (96) || m > n || n > 900,000 || root ≥ m || bits ∉ 1..=20`.
2. `pages = m/256 + N + 2` (`= m/256 + 98`); `stop = min(u32::MAX >> bits, 65,535)`, which is
   **32,767 at bits 17 and 16,383 at bits 18**. Refuse if `m > 2^bits ||
   pages ≥ 65,535 || pages·512 > n || lens.len() > stop`.
3. **`interval_rle::edited_length(o, n, m, root, bits)?`** (`src/open/interval_rle.rs:387-710`):
   - **Requires** `rle_meta.valid`, no `predecessor`, empty `extra`, `n ≥ 5`, `m ≥ 96`.
   - **Mass check:** `raw_mass == n`, else decline.
   - **Per byte `a` with AaBands:** binary-search `J(a,2)` (rows starting `aa`) and `J(a,3)`
     inside `J(a,1)`, using `cmp2_single_hop`/`cmp3_single_hop` (`:176`, `:208`: each probe reads
     one `edges[mid]` and the first bytes of its word). Intersect with the AaBands, then
     `emit_band_range_hits` (`:333`, binary search plus `locate_at` `:257`).
   - **Suffix and interior bands** add further hits. Each hit is `(row, j, letter)`: the count
     byte of an RLE1 quartet at offset `j` of row `row`'s word.
   - **Caps and guards:**
     - Refuse at ≥ 4,096 hits (`:542`, `:564`, `:581`), then sort.
     - **Guard A:** no hit in the first 4 output bytes from `mark` (`locate_at(mark, j)`, `:585`).
     - **Guard B:** no duplicate `(row, j)`, no count byte equal to its letter, no disjoint quartet
       starting at the count byte (`:599`).
   - **Edits:**
     - For each row with hits: build `edit_buf` (the count byte replaced by `count` copies of the
       letter) and push a **new dictionary entry**, inline if ≤ 16 B, else appended to
       `spelling` with `long_slot`. Then set `edges[x] = new_code << bits | (e & mask)`, keeping
       the target.
     - Refuse if `lens.len() ≥ stop` or `final_n > 2n`. On refusal, edges, lens, inline16 and
       spelling are rolled back.
   - **Returns** `final_n`, the **post-RLE1 block length**.
4. Refuse if `end == 0 || end > 2n || lens.len() > stop`.
5. `self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch = buf.pre)?` (§2.7).
6. `mem::swap` `slots ↔ inline16`, `widths ↔ lens`, `long ↔ spelling`. The Program now owns the
   dictionary; the Kernel gets the vectors the Buffer's previous Program held (capacity reuse,
   empty for a fresh Buffer). `self.len = end`. Back in `plan` it returns
   `Plan{end: bit_pos, level, len: end, crc}` (`contiguous.rs:161-167`).

### 2.7 Record and chase: `Program::record` → `Arena::chase_pages` → `run_out_u16_const_bits`

- **`record`** (`program.rs:99-126`): `bytes = max_pages·512`, refused if `> n`. `buf.pre` is
  reserved and resized with **zeros only if shorter** (once per fresh Buffer). It calls
  `chase_pages(links, root, bits, stop, end = pre.len(), max_pages, pre)`, then sets
  `segments = path.map(|s| (head[s], tail[s], used[s]))`, which is `(u16, u16, u16)` × 96.
- **`chase_pages`** (`src/open/out_tail_tour.rs:967-1060`):
  - **Anchors:** `at[i] = (root + i·m/96) % m` for i in 0..96 (`:979`). These are evenly spaced
    in **retained-rank (row-order) space** starting at the primary row's rank, **not** in text
    order.
  - **Sentinels:** `initial[i] = replace(links[at[i]], (stop << bits) | at[i])`. Each anchor's
    link becomes a self-loop carrying the stop code. `initial[i]` is the anchor's own outgoing
    link, so segment `i` starts with anchor `at[i]`'s word.
  - **Dispatch** (feature `chase-wide-const-bits`): bits 17 → `run_out_u16_const_bits::<17,12>`,
    18 → `<18,12>`, otherwise `run_out_u16_v2_fast` (8 lanes; Wikidata blocks with
    m ≤ 65,536, i.e. 1 of 233).
  - **Restore:** `links[at[i]] = initial[i]` (`:1053-1055`).
- **`run_out_u16_const_bits::<BITS, L = 12>`** (`out_tail_tour.rs:1606-1725`):
  - **State:** `state[12]` (u32 link words), `owner[12]` (segment id), `batch[12][32]` (u16, 768
    B on the stack), `follower[96]`, `taken`, `num_pages`.
  - **Inner loop:** 32 steps × 12 lanes, with no data-dependent branch (`:1638-1646`):

    ```
    x = state[lane]; batch[lane][step] = (x >> BITS) as u16; state[lane] = links[x & MASK];
    ```

    Per hop: one 2 B stack store and **one dependent random 4 B load** from `edges[..m]` (255–906
    KiB on Wikidata, against a 256 KiB L2). The 12 lanes give 12-way MLP.
  - **After each quantum, per lane:**
    - `done = (state >> BITS) == stop`;
    - `len` = position of the stop code in the batch, else 32;
    - `taken += len`; refuse if `taken > m || len == 0`.
    - If the lane's segment tail page is full (256 codes) or absent, allocate a page: refuse if
      `num_pages ≥ max_pages`; `next_page.push(NONE)` and link it.
    - A full quantum copies 64 B (`write_u16_quantum32_fast`) to
      `pre[page_start(p) + tlen·2]`, where `page_start(p) = pre.len() − (p+1)·512` (pages laid
      backwards from the end); a partial quantum uses an element loop.
    - If done: `offset = (x + m − root) % m`; `id = ceil(offset·96/m)`. Refuse unless
      `id < 96 && id·m/96 == offset` (it must be exactly an anchor). Then
      `follower[part] = id` and the lane takes the next unstarted segment.
  - **End:** refuse if `taken ≠ m`. `trace_cycle(&follower)` (`:1958`) must find a single cycle
    of all 96 segments from segment 0; it returns the path order.
  - **Wasted turns:** a finished lane, or one with no segment left, keeps hopping its sentinel
    until the quantum ends. Film block 1: 309 rounds × 12 lanes = **118,656 turns for 89,874
    hops** (`docs/site/stages/chase.md:56`).
- **Outputs:**
  - the page tape `buf.pre`: `P` pages of 512 B holding 256 u16 codes each, `P ≈ m/256 + ≤ 96`
    (495 on average, 278 KB reserved at the mean `m`);
  - `Arena.next_page: Vec<u16>` (`P` entries);
  - `segments` (96 × 6 B).
- **Where output offsets come from.** **Nowhere in the chase.** Neither byte offsets nor prefix
  sums of word lengths are formed. The byte position of every word is fixed only in emit, by
  sequential accumulation over segments in `path` order (§2.9). The 96 segments exist for chase
  memory-level parallelism, not for parallel spelling.

### 2.8 What the plan leaves behind (`Buffer`, `contiguous.rs:80-86`)

Until the block's in-order finish, its `Buffer` holds:
- `program: Option<Box<Program>>`: `len`, the `next_page` arena, `segments`, and the dictionary
  (`slots: Vec<[u8; 16]>`, `widths: Vec<u8>`, `long: Vec<u8>`);
- `pre: Vec<u8>`, the page tape;
- `runs` and `settled_crc`, unused on this route.

The Decoder's `s.rle`, `edges` and the rest are free for the next block.

### 2.9 Finish: `Buffer::finish` → `Program::finish` → `Program::emit` (`program.rs:130-185`)

- **Checks.** `Buffer::finish` (`contiguous.rs:249`) sees `program.len != 0` and calls
  `prog.finish(&pre, dst, k)`, which requires `len == dst.len()`.
- **`emit`.** For each segment in path order, follow its pages via `next_page`:
  - `raw = pre[page_start(p) .. + words·2]`, with 256 codes per page except the last
    (`count`).
  - `spell_program_page(raw, &mut dst[d..], slots, widths, long, avx2)`
    (`out_tail_tour.rs:818`):
    - if `cnt·16 ≤ dst_len` → `spell_codes_fast` (`:773`) → `spell_inline_long_avx2` (`:528`)
      → `spell_inline_long_body::<true>` (`:465-520`, loop aligned to 64 B);
    - per code: one u16 load from the page, one `widths[w]` byte load;
    - **if not LONG: an unconditional 16 B copy from `slots[w]`** to `dst`, then `dst += len`
      (the overshoot is overwritten by the next code);
    - **LONG:** `long_word(slot, long)` (start/end from the slot); bounds test
      `end > end_max || end + (cnt−wi−1)·16 > limit` → `ChunkHit::Long` (exact `copy_from_slice`
      in the caller). Otherwise `copy_long_avx2_bl64` (`:380`): for 16–64 B four overlapping
      16 B loads then four stores; for > 64 B a 64 B AVX2 loop plus an overlapped 64 B tail; for
      < 16 B a cold `memcpy`.
    - Near the end of the block (`d + remaining·16 > dst_len`), exact per-code copies
      (`:867-878`).
  - **CRC:** when `d − at ≥ 32 KiB` (`TILE`, `program.rs:13`),
    `crc::update_with(sum, &dst[at..d], k)` (`src/crc.rs:51` → PCLMUL `clmul_update` for
    ≥ 128 B). Final partial tile at the end.
  - Returns `(d == len).then_some(!sum)`.
- **Worker comparison.** The result is compared with the block's stored CRC
  (`contiguous.rs:401`). A mismatch fails the whole attempt (production then reports
  `ErrorKind::BlockCrc`).
- **Per output byte.** One write into the lazily zeroed destination (**first touch happens
  here**) and one CRC read of the same bytes while still in L1/L2.
- **No separate RLE1 pass.** The dictionary already spells post-RLE1 bytes (§2.6).

---

## 3. Data-structure inventory (per block unless stated)

"Zero" means zero-filled on growth only, unless marked "per block". Life: **W** = per worker per
call (grows to the largest block), **B** = rebuilt per block, **J** = lives with the Buffer until
the block's finish.

| structure | type, element size | elements | typical bytes | writer → reader | zero | life |
|---|---|---|---|---|---|---|
| `SymBuf.bytes` | `u8` | `S` (cap 900,100) | 107 KB used | Huffman → bitmaps, front | no (reserve) | W cap / B content |
| `ScanScratch` | boxes | fixed | ≈ 120 KiB | Huffman | (inferred: initialised once) | W |
| `Ranks.lit`, `Ranks.one` | `u64` | `S/64 + 3` each | 2 × 13.4 KB | `bitmaps` → `front`, `strip_runs` | no | B |
| `s.rle` (work buffer) | `u8` | `max_len + 16 + 524,288` = 1,424,304 | 1.42 MB | queues: `front`; tape: elimination and seal | **yes, `resize(.., 0)`** on first block | W |
| ⤷ OutQ16 queues `s.rle[0 .. used·2048]` | u16 ranks in 2 KiB chunks (1,008 used + 16-rank guard) | `m` ranks in `Σ_a ceil(thin[a]/1008)` chunks *(inferred)* | ≈ 228 KB payload, ≈ 0.23–0.4 MB span *(inferred)* | `front` (32 B stores) → `wire_fwd_edges_aa` | no | B |
| ⤷ flat tape `s.rle[used·2048 ..]` | `u8` words (len ≤ 8191 inline; 4 B prefix beyond) | `St` joins | ≤ 512 KiB; mean 141 KB written (`put_bytes`) | elimination joins → seal | only `v[..256]` per block | B |
| `Spill.next` | `u32` | 695 (`in_out`) | 2.8 KB | `queue!` → reader refill | yes (`NONE`) on growth | W |
| `Spill.cuts` | `[u32; 256]` | 14 rows (epochs ≤ 13 used) | 14 KiB | `queue!` on epoch crossing → reader | **≈ (14 − epochs) KiB per block** *(inferred)* | B |
| `Heads` | `[u32; 256]` + 2 | 1 | 1 KiB | `queues.finish` → `ReaderOf`, `free_offset` | — | B |
| `Ranks.strips` | `u32` × 3 per strip `[from, thin_before, width<<8 \| byte]` | `3·ns` (cap `3·(max_len/17 + 4)`) | 39 KB used, 635 KB reserved | `strip!` → `edges[..3ns]` copy | no | B |
| `Ranks.{rows, thin, thick}` | `[u32; 256]` | 3 | 3 KiB | `front` → construction, `starts` | — | B |
| `edges` | `u32` | `max(5ns + 4(3ns+3), m)` = `max(17ns + 12, m)` | 456 KB at the mean m (220 KB arena region at the mean ns) | see phases | **yes, on growth** | W cap / B content |
| ⤷ phase 1: `edges[0..3ns]` strips, `[3ns..5ns]` image | `u32` | `5ns` | 65 KB | copy + `rank_nodes_from_edges` → arena build | — | B |
| ⤷ phase 2: Narrow arena `edges[5ns ..]` | 4 × `u32` per node | `N0` ≤ `3ns + 3` | 124 KB at the mean `N0` | build → elimination → `assign_bottom` → seal | — | B |
| ⤷ phase 3: long-dedup table `edges[0..1024]` | `u32` | 1,024 | 4 KiB | seal | **per block** | B |
| ⤷ phase 4: links `edges[0..m]` | `u32` = `code << bits \| target` | `m` | 456 KB | wiring; `edited_length` code edits → chase | — | B (read by the chase) |
| `bands` | `Band(u64)` | `B` | 28 KB | seal → wiring | no | B |
| `inline16` (→ `Program.slots`) | `[u8; 16]` | `D` | ≈ 29 KB *(inferred)* | seal, `edited_length` → emit | per block: 256 literal slots | B → J |
| `lens` (→ `Program.widths`) | `u8` (1..16 or `LONG = 0xFF`) | `D` | ≈ 1.8 KB | same | per block: 256 entries | B → J |
| `spelling` (→ `Program.long`) | `u8` | Σ distinct long words + RLE1 long edits | not measured here | seal, `edited_length` → emit | no; `reserve(48 KiB)` | B → J |
| `rle_meta` (`RleMeta`, `interval_rle.rs:47`) | `first[256]`, `ret_start[257]`, `aa_band_starts[257]`, Vecs of `AaBand` 16 B, `SuffixBand`, `InteriorBand`, `Hit`, revert, edit_buf | ≤ `B` bands each; hits < 4,096 | a few KiB | seal and wiring → `edited_length` | `reset` per block | B |
| `Program.arena.next_page` | `u16` | `P` | ≈ 1 KB | chase → emit | cleared per chase | J |
| `Program.segments` | `(u16, u16, u16)` | 96 | 576 B | record → emit | — | J |
| `Buffer.pre` (page tape) | `u8` pages of 512 B (256 × u16 codes) | `(m/256 + 98)` pages reserved, `P` used | 278 KB reserved at the mean m (≤ 513 KB) | chase → emit | **yes, once per fresh Buffer** | J (Buffer recycled in the call) |
| chase stack | `batch[12][32]` u16, `state`, `owner`, `follower` | fixed | ≈ 1.5 KB | chase | — | per chase |
| destination | `u8` | output length | 900 kB a block | emit → CRC | **lazily zeroed** (OS pages, first touch in emit) | call |

Totals and live set *(inferred)*:
- **Per worker:** roughly 1.42 MB `s.rle` + ≤ 0.9 MB `edges` + 0.9 MB `syms` cap + small tables.
- **Per in-flight Buffer:** about 0.28–0.51 MB `pre` + the dictionary.
- **Live set:** with up to about 50 Buffers live (window 40), it exceeds the 20 MiB L3 beside the
  streaming 838.8 MB destination.

---

## 4. Definitions and invariants the code relies on

- **Thin run / strip.** A maximal L run of width ≤ `LIMIT = 16` (`open.rs:2324`) is thin; one
  wider is a thick strip. A strip containing the primary row `p` is split into
  `[from, p)`, the singleton `p` (thin, retained) and `(p, end)`. The fragments stay thick even
  when short (`ranks.rs:459-474`; the records route's `split`, `open.rs:154`).
- **Retained row.** A row whose L byte lies in a thin run, or the primary row. Its
  **retained rank** is its index among retained rows in **row order**, `0..m`. The front assigns
  it as the running counter `epoch<<16 | low` (`ranks.rs:378-428`).
- **Byte queue.** For byte `a`, the retained ranks of rows with `L = a`, in row order. The front
  stores u16 low halves with epoch cuts at every 2^16. `thin[a]` is the queue length. The
  **seal's `k` space** runs through 0..m in byte-major order of these queues, and the wiring
  reads the queues in that same order.
- **`ret_start[a]`.** The retained rank of the first F row of byte `a`, so
  `J(a,1) = [ret_start[a], ret_start[a+1])` are the retained rows whose suffix starts with `a`
  (`retained.rs:35-58`; `interval_rle.rs` comments).
- **Word.** The bytes from a retained row `x` up to the next retained row `y` along the forward
  walk Ψ (`y = Ψ^k(x)`, `k` the first-return time) *(inferred from the seal, mass check and
  spelling)*:
  - spelled as `tape word ++ [a]`, where the tape word is the L bytes of the eliminated strip rows
    passed through (strip atoms joined by elimination) and `a = L[y]`, the byte whose queue `y`
    came from (`out_scratch_flat.rs:736-859`);
  - equivalently `T[pos(x) .. pos(y))`;
  - `Σ_x |word(x)| = n` is checked (`raw_mass == n`, `interval_rle.rs:405`);
  - a one-byte word (`wlen = 0`) has code = byte.
- **Code / dictionary.** `code < lens.len() ≤ stop`.
  - 0..255 are the literals (1 byte).
  - Inline codes (2..=16 B) are stored in a 16 B slot with their length.
  - `LONG` codes have `lens = 0xFF` and their slot holds `[start u32, end u32]` into `spelling`
    (`open.rs:3204-3220`).
  - Emit relies on every code from `edges` being `< widths.len()` and every non-LONG width being
    ≤ 16 (`out_tail_tour.rs:812-814`; established by capture).
- **Final node.** A survivor of elimination: width (retained rows), bottom coordinate (first
  source retained rank) and word.
- **Band.** A maximal piece of one final node inside one byte's `k` range: a run of consecutive
  targets in byte `a`'s queue with the same word, whose sources are the consecutive retained
  ranks `dst .. dst+span`. `Band(u64) = end_k:20 | dst:20 | code:24` (`open.rs:80-100`).
  Consecutive targets with the same byte and word have consecutive sources because LF preserves
  order within a byte *(inferred)*.
- **Link.** `edges[x] = code(x) << bits | y` for each retained source `x`, where `y` is the next
  retained row and `bits = ceil(log2 m)`. Invariants:
  - every target `< m` (the chase's SAFETY note, `out_tail_tour.rs:987-992`);
  - `m ≤ 2^bits` (capture);
  - `edited_length` changes only code halves;
  - the links form **one cycle of length m** through `root = mark` (checked by `taken == m` and
    `trace_cycle`).
- **Narrow arena invariant I** (`out_scratch_flat.rs:1770-1781`): node ids are in
  `[0, nodes) ⊆ [0, 65,536)`, both cyclic lists are closed, image ids are in `1..=domain_end`,
  and word offsets are ≤ `limit`. `rank_nodes_from_edges` asserts it; the bm8 kernel's B5 safety
  rests on it (Lean proof `LeanBwt.HillClimbCounts.bm8_inline32_bounds` for the 32 B join).
- **Spiral certificate.** `widest ≤ 32,768` → the plain loop (`endpoint.rs:101-107`); otherwise
  spiral contraction.
- **Segment / page.** A segment runs from anchor `i` (inclusive) to the next anchor (exclusive)
  along the tour. A page holds 256 u16 codes; a segment's pages are chained through `next_page`.

---

## 5. The chase in detail (pricing view)

| item | value | source |
|---|---|---|
| lanes, quantum | 12 lanes (`L = 12`, const BITS 17/18), 32 hops a quantum. 8 lanes (`LANES`) in `v2_fast` for other bits | `out_tail_tour.rs:13-19`, `:997-1030`, `:1606` |
| starts | 96 anchors `(root + i·m/96) % m` in retained-rank space; lane `k` starts at `initial[k]`; the next unstarted segment goes to the first lane that finishes | `:979-983`, `:1702-1711` |
| stop detection | sentinel self-loop at every anchor, code `stop`; checked once per quantum per lane (`position` over 32 u16) | `:1653-1661` |
| per hop | `mov`; `shr imm`; `movw` to the stack batch; `and imm`; dependent `mov` load of `links[idx]`. No branch | `:1638-1645` |
| per quantum per lane | about 10 scalar checks; page allocation every 8 quanta; one 64 B copy to the page tape | `:1648-1713` |
| output | u16 code pages, laid backwards from the end of `buf.pre` | `:44`, `:1684` |
| offsets | **none**: offsets are fixed by emit's sequential `d += len` | `program.rs:140-185` |
| refusals | `taken > m`, `len == 0`, `num_pages ≥ max_pages`, a stop not on an anchor, `taken ≠ m`, a non-single cycle. All → capture `None` → records route (§7) | `:1662-1717`, `:1958` |
| measured shape (film block 1, m = 89,874) | segments average 936 hops (min 3, max 4,557); 309 rounds × 12 = 118,656 turns; links 351 KiB | `docs/site/stages/chase.md:34-56` |

---

## 6. Spelling, CRC, first touch (pricing view)

- **Per code** (`out_tail_tour.rs:488-518`): 1 u16 load (sequential page), 1 byte load
  `widths[w]` (≈ 1.8 KB table), 1 branch on LONG, then:
  - **Inline:** a 16 B load `slots[w]` (≈ 29 KB table, L1/L2) and a 16 B store at `dst`, then
    `dst += len`.
  - **LONG:** an address computation from the slot, a 2-way bounds test, and `bl64`: four 16 B
    load/store pairs for 16–64 B (61.3% of Wikidata LONG words, source comment `:384`), or a
    64 B loop.
- **Hop mix** (film block 1, `chase.md:328-330`):

  | code class | share of hops | share of bytes |
  |---|---|---|
  | one-letter | 83.0% | 8.3% |
  | 2–16 B | 9.5% | 5.4% |
  | ≥ 17 B | 7.5% | 86.3% |

- **CRC:** PCLMUL fold over each 32 KiB tile just written (`program.rs:169-172`; `crc.rs:51-58`).
- **First touch:** the destination comes from `alloc_zeroed` (lazily zeroed). Emit's stores are
  the first writes, so each 4 KiB page faults in the spelling loop. Measured parts are quoted in
  §10.

---

## 7. Checks, refusals and fallbacks (what leaves Open, and at what cost)

**Block-level fallbacks** (cascade in `Decoder::plan`, `contiguous.rs:147-234`). Each later rung
re-does earlier work.

| rung | taken when | extra cost on refusal |
|---|---|---|
| **R0 direct** (`try_front` + `try_program_ranks`) | §2.2 gates pass and §2.3–2.7 succeed | — |
| **R1 records + Program** (`runs::front_compact`, `runs.rs:925`, then `try_program`, `open.rs:3773`) | R0 refused anywhere, and `n ≥ 65,536` | redoes MTF/RLE2 and writes run records (`Runs`), then Pass 1 (`construct_capped::<true,true>`, `open.rs:696`, with `within_cap` for dense caps), induction, wiring, capture *(inferred: a structural refusal in R0, such as `edited_length` or the code cap, will likely refuse again here)* |
| **R2 records + Open walk+settle** (`invert_and_unrle_runs`, `open.rs:2830` → `try_run_with_settle`, `open.rs:1622`) | R1 refused | a third construction, then `try_walk_settle` (fused walk + 8 KiB RLE1 + CRC into `buf.pre`). `FinishedCrc(crc)` is checked against the stored CRC (`contiguous.rs:197-203`), then finish copies `pre` to `dst` |
| **R3 Segmented** (`OpenCellsOf.fallback: Segmented`, `open.rs:2391`) | `cap` is `None` or `within_cap` fails; or Open refused inside R2 (`NotHandled`) | T-vector inversion + `rle::plan`; the finish expands runs with 32 B writes + CRC per 64 KiB (`contiguous.rs:273-307`) |
| **R4 column route** (`mtf::mtf_compact` + `Segmented::invert(_in_place)`) | `takes_runs_compact` false (`contiguous.rs:220-234`) | — |

**Refusals inside R0** (each → R1):

| stage | refusals |
|---|---|
| front | the gates of §2.2; literals > 16%; too many strips; `max_len > 900k` or `S ≥ 2^24`; bitmap length; first literal past 21; digit span > 22; `from + total > max_len`; strip list full; chunks exhausted (`chunks == in_out`); 14 epochs; `n > max_len` or `p ≥ n` |
| cap | `r/n` outside `[1/64, 0.21)`; `m` or `ns` over the dense cap; `m == 0` |
| construction | `ns > 21,844` (Narrow); tape `limit < 4,096`; tape overflow (`failed`); `lens.len() − 1` over the code bits; `m < 256` (`lanes::fits`) |
| capture | `m < 96`; `root ≥ m`; `pages·512 > n`; `lens.len() > stop` (16,383 at 18 bits, 32,767 at 17) |
| `edited_length` | mass ≠ n; ≥ 4,096 hits; Guard A or B; `final_n > 2n`; dictionary full |
| chase | see §5 |

**Attempt-level failures** (each → the whole input re-decoded by production, which returns the
exact bytes or the exact error):
- a Huffman or bitstream error, or overrun (`.ok()?`, `contiguous.rs:127-139`);
- `p ≥ n` after the records front (`:173`);
- `rle::plan` errors (RLE1 overrun or malformed runs on R2–R4);
- the block CRC (`contiguous.rs:401`; production then reports `BlockCrc`, `src/lib.rs:1340`);
- any panic: elimination `step_out_of_range`, the arena-build asserts, the seal asserts (caught
  at `contiguous.rs:535`);
- an invalid post-join stream walk or combined CRC (`valid`, `:414`);
- allocation failure.

On Wikidata ×1 the route test asserts that **every Open block is captured as a Program**
(`ProgramCaptured == open`, `RankBuilt == open`, `ElimBm8 == open`, `RankFallback == 0`;
`tests/kernel_routes.rs:181-213`).

---

## 8. Features on by default and what they select (x86-64, AVX2)

`Cargo.toml:60-70`:

```
default = [atlas-elim-bm8, atlas-magic-avx2, atlas-settle-v6, front-ranks, out-scratch-flat,
           par-fused, retained-ranks, settled-ranks, worker-kernel-stack]
```

Implications:
- `front-ranks → program-ranks → retained-ranks → out-scratch-flat` (`:101-116`);
- `settled-ranks → front-ranks`;
- `worker-kernel-stack = chase-wide-const-bits + elim-v6b (no-op alias) + spell-inline-long +
  wire-branchless` (`:266-271`).

| feature | selects on this route |
|---|---|
| `front-ranks` | §2.3 front (`runs::ranks`) and `construct_ranks` (§2.4) inside `Decoder::plan` (`contiguous.rs:148`) |
| `program-ranks` | allows retained-rank construction when `rle_meta.enabled` (Program capture) |
| `retained-ranks` | `rank_nodes_from_edges` arena build (§2.4b) and the `5ns` header |
| `out-scratch-flat` | flat tape in the dead tail of `s.rle`; `Program` (deferred tour); `edited_length`; `FlatSlice` seal |
| `atlas-elim-bm8` | `eliminate_narrow_bm8_avx2` (§2.4c) |
| `atlas-magic-avx2` | AVX2 block-magic scan in `candidates` |
| `wire-branchless` | `fill_fwd_overlap_branchless` (§2.5). The AVX2 masked wiring runs only when `collect_aa` is false, i.e. not here |
| `chase-wide-const-bits` | 12-lane const-bits chase for bits 17/18 (§2.7) |
| `spell-inline-long` | `spell_program_page` → `spell_inline_long_avx2` with `bl64` LONG copies (§2.9) |
| `atlas-settle-v6` | **not used on this route** (R2 settle only); the route test expects `SettleV6Avx2 == 0` for `decode_parallel` (`tests/kernel_routes.rs:140-160`) |
| `settled-ranks` | streaming and pool routes' `queue_ranks` (`src/lib.rs:732-800`); **not this route** (`contiguous.rs:149` passes `short = false`; `ROOM` unused) |
| `par-fused` | the in-memory pool route; not this route |

Off by default and relevant as alternatives: `elim-pair33`, `spell-xmm8`,
`spell-literal-prefix`, `atlas-fused-seal-wire`, `atlas-elim-v6c` (relaxes asserts),
`split-flatq`, `compact-flat`, `a6b-endpoint-redesign`, `mtf-fold`.

---

## 9. Counters and instrumentation that report counts without timing

| tool | what it reports | command | caveats |
|---|---|---|---|
| route hits (`kernel-hits`, `src/kernel_hits.rs`) | process-wide totals per kernel choice: `ProgramCaptured`, `RankBuilt`, `RankSkipWide`, `RankFallback`, `ElimBm8`, `ElimNarrow`, `ElimGeneral`, `ElimSpiral`, `OpenConstruct`, `WalkSettle*`, `SettleV6*`, `Magic*` | `MIBZ2_WIKIDATA=corpora/wikidata.bz2 cargo test --release --features kernel-hits --test kernel_routes -- --nocapture --test-threads 1` | totals, not per block. Forces the i9 cell with `with_machine(Machine::of(10, 2, 20<<20))`, so the direct route runs on this 4-core VM (it has AVX2 + PCLMUL). Not run in this mapping |
| block census (`census`, `src/census.rs`, `examples/census.rs`) | one TSV row per Open block: n, p, records, m, runs, runs and rows by length class (1, 2–3, 4–16, 17–127, 128+), strips, words, bands, longest, cycles, marked cycle, LF distance stats | `cargo run --release --features census --example census -- corpora/wikidata.bz2 OUT.tsv` | records route (`invert_runs`/`invert_and_unrle_runs`; `queue_ranks` is disabled under `census`) via `BzReader::parallel_workers(.., 1, ..)`. Same construction, so the same m/strips/bands *(inferred; the e2e tests assert rank ≡ records construction)*. **`words` and `longest` will read 0 now**: the out-scratch-flat seal never sets `Counts.words/longest` (only the non-OSF path at `open.rs:628-633` does) *(inferred)*. The committed 2026-11-24 census predates this and has words = short + long bands |
| cost-map probe (`research/cost-map/{cost_probe.rs, cost_driver.rs, patch_wt.py}`) | per block: steps, self/bot/top/equal, removed widths, zorich batches, puts, put_bytes, bands (short/long), tour_len, num_pages, long_spells, rle1_runs/extra bytes (`results/block-costs.tsv`) | *(inferred)* `git worktree add W <pin>; python3 research/cost-map/patch_wt.py W; (cd W && cargo run --release --features cost-count --example cost_driver -- count corpora/wikidata.bz2 out.tsv)` (usage string `cost_driver.rs:282`) | patches a throwaway worktree with exact-once anchors; exits if master moved (not tried here). Instruments the 0.5.33-era records route, not `construct_ranks` |
| campaign capture harness (`research/uc-intermediate/harness`) | per full block: L, T, SA, LCP files + manifest (n, primary, crc, r, records). m, strips, thin/thick histograms and words follow exactly from L/T | see `research/uc-intermediate/README.md` "Replay" | analysis oracle; nothing from the decoder's internal counts |
| others | `examples/route_census.rs` (`--features moonshot,census`, routes + timings); `examples/spelling_census.rs` (`stats FILE.bz2`: mirrors the spelling constants); `examples/rauzy_census.rs`; `examples/worker_l3_footprint_census.rs` (`cargo run --release --example worker_l3_footprint_census -- corpora/wikidata.bz2 --x4`); `examples/occupancy.rs` (`trace`, timeline); `examples/phases.rs` (stage timing, Segmented era); `examples/lever_counts.rs` (`memory-lever`, Cells kernel); `examples/induction_trace.rs` (`induction-trace`, LazyCells, not Open); `examples/fresh_call.rs` (`fresh_call FILE WORKERS CALLS`, timing only) | — | timing tools are not evidence on this VM (campaign rule 2) |

No hook reports per-block counts **from the front-ranks construction itself** (`construct_ranks`
fills `Counts{n, runs, retained, thick, bands, steps, open_nodes, spirals}` but nothing exports
it). Per-block counts come from the census (records route) or from the captures.

---

## 10. Existing documentation with stage prices (quoted, with pins)

These are measurements of older builds. The direct route has since changed: Pass 1 has been
skipped since 0.5.38 (#3940), the 12-lane chase has run since 0.5.35, and V6b and bm8 are in.

**`docs/site/stages/index.md`**, stage table. "v0.5.33 default build", i9 `bench-stage-counters-i9`
(PR #3718, SMT-corrected Top-Down, median of 7 on `wikidata-x4.bz2`); planner PR #3759:

| stage | count | fitted price | i9 1T | 10T stream | 10T direct |
|---|---|---|---|---|---|
| Huffman | `huff_syms` | 2.63 ns/sym | 11.2% | 13.9% | 9.6% |
| MTF & runs | `mtf_runs` | 4.62 ns/run | 9.7% | 11.9% | 8.8% |
| Pass 1 | `mtf_runs` | 1.53 ns/run + 22.5 ns/strip | 10.6% | 11.9% | 9.4% |
| Induction | `steps` | 38.2 ns/step total; 21.5 elim | 15.0% | 18.2% | 14.4% |
| Wiring | `bands` | 0.39 ns/row + 17.0 ns/band | 3.7% | 4.6% | 5.5% |
| Chase | `m` | 2.69 (1T) / 3.09 (10T) ns/row | 12.6% | 14.2% | 11.5% |
| Spelling | `m` | VM 0.98/row + 31.3/long; i9 +15.2/long | 13.3% | 22.4% fused | 30.0% |
| Settle | `n` | VM 0.83 RLE1 + 0.10 CRC ns/B | 20.5% | 0.1% sep | 4.5% |
| fallback/magic/overhead | — | — | 3.5% | 2.8% | 6.4% |
| total | — | — | 6.010 G cyc | 5.094 G cyc | 7.248 G cyc |

The totals correspond to 0.74 / 5.59 / 4.33 GB/s.

Headroom table, 1T price/floor and 10T price/floor in ns:

| unit | 1T | 10T |
|---|---|---|
| spell+settle per row | 3.59/1.09 | 2.19/1.18 |
| elimination per step | 9.73/4.91 | 10.86/5.33 |
| Pass 1 per run | 1.82/0.98 | 1.87/1.07 |
| Huffman per symbol | 1.27/0.85 | 1.45/0.93 |
| chase per row | 1.25/0.51 | 1.39/0.93 |
| MTF per run | 1.68/1.27 | 1.88/1.38 |
| wiring per row | 0.39/0.20 | 0.45/0.22 |
| `elim_seal` per band | 10.34/5.46 | 11.54/5.92 |
| `elim_construct` per strip | 10.34/7.18 | 11.54/7.79 |

Counts on the 233 Open blocks of Wikidata ×1, sum / mean:

| count | sum | mean |
|---|---|---|
| `n` | 209,697,662 | 899,990 |
| `m` | 26,567,581 | 114,024 (median 101,980; range 65,112–231,600) |
| `n/m` | — | 8.39 |
| steps | 2,668,970 | 11,455 (bot 2,713, top 4,506, equal 4,236, self 0) |
| strips | 755,021 | 3,240 |
| bands | 827,858 | 3,553 |
| `long_spells` | 1,707,792 | 7,330 |
| `huff_syms` | — | 107,171 |
| `mtf_runs` | — | 70,047 |
| `rle1_runs` | — | 52 |

The conservation laws hold with residual 0. 10 GB/s = 83.88 ms.

**`docs/site/stages/chase.md`.**
- Film block 1: m = 89,874; links 351 KiB; 96 segments averaging 936 hops (3 to 4,557); 309
  rounds × 12 = 118,656 turns.
- The 12-lane kernel takes 232 of 233 Open blocks; the page's counter tables are 8-lane v0.5.33
  measurements.
- Links span 255–906 KiB against the 256 KiB L2.

**`docs/site/stages/spelling.md`** (v0.5.33 counters):

| route | cycles | share | IPC |
|---|---|---|---|
| 1T | 800.5 M | 13.3% | 2.19 |
| 10T stream, fused | 1,138.7 M | 22.4% | 2.19 |
| 10T direct | 2,174.4 M | 30.0% | 1.06 (backend 40.5%) |

The fits: VM spelling 0.98 ns/code + 31.3 ns/long; i9 settled walk 2.13 ns/row + 15.2 ns/long
(1T) and 2.58 + 14.1 + 26.6/rle1_run (10T).

**`docs/site/stages/mtf-and-runs.md:9`, `pass-1.md:9`.** Since 0.5.38, `decode_parallel` queues
ranks in the MTF stage and skips Pass 1 (#3940). The 0.5.38 CHANGELOG reports 0.96 of the time
on four copies at 10 threads for that change.

**`research/cost-map/README.md`**, release profile 0.5.35 (`de62367f`; `results/release-prices.json`):

| item | value |
|---|---|
| `decode_parallel` wall anchor | 149.79 ms (call only) |
| long-word visit | **8.685 ns** 1T, measured (#3877, pin `cacf92d0`, 45.7–46.8 cycles a visit); 9.43 ns 10T, clock-scaled |
| wiring | 0.294 ns/row, provisional paper estimate; 3.76 ns/band, provisional VM marginal |
| first touch, 1 worker (5.29 GHz) | 3,725 kernel cycles/page + 1,013 copy cycles/page |
| first touch, 10 workers (4.90 GHz) | 4,270 + 1,053 (#3906, pin `4ec4a8a9`, 4 KiB pages, THP off) |
| first touch on the critical path | 12.5 ms of 143.6 ms |
| unnamed residual | 49 ms CPU (4.9 ms wall) |
| bands | 3,553.04 a block = 3,502.6 node starts + 50.5 bucket splits |

From `release-prices.json`, `par_fused_stages` (pin `a736fc31`, stage CPU ms on ×4):

| stage | CPU ms |
|---|---|
| magic | 24.2 |
| Huffman | 139.3 |
| MTF | 129.1 |
| Pass 1 | 133.6 |
| induction | 191.4 |
| wiring | 55.3 |
| chase/walk | 152.3 |
| spell+settle | 241.7 |
| other | 24.5 |

That run's wall was 109.1 ms.

**`frontier/DECODER.md`.** Historical station view: v0.5.23 Wikidata ×4 pinned 10T/8W at
174.9 ms (4.80 GB/s); 10 GB/s ≈ 83.9 ms; 20 MiB L3 footprint notes (worker live-set census).
Release figures for `decode_parallel` ×4 at 10 threads: 0.5.35 6.085 GB/s; 0.5.38 6.67 GB/s by
the CHANGELOG (the campaign's 125.77 ms anchor).

---

## 11. Per-block counts on Wikidata ×1 (233 Open blocks)

From `research/cost-map/results/block-costs.tsv` and
`docs/journal/2026-11-24-wikidata-block-census/census.tsv`. Every Open block has
n ≥ 899,809. The other 198 blocks total 8,895 bytes, each ≤ 1,185.

| count | mean | p50 | p90 | max |
|---|---|---|---|---|
| Huffman symbols `S` | 107,171 | 96,414 | 152,323 | 199,769 |
| run records | 70,047 | 61,108 | 103,825 | 185,251 |
| maximal L runs `r` | 64,985 | 56,032 | 99,478 | 179,972 |
| thin runs (1 / 2–3 / 4–16) | 46,574 / 8,983 / 6,188 | | | |
| strips `ns` (17–127 / 128+) | 3,240 (2,499 / 741) | 3,433 | 3,918 | 5,264 |
| retained `m` | 114,024 | 101,980 | 168,897 | 231,600 |
| initial nodes `N0` | 7,738 | 7,995 | 9,235 | 12,835 |
| steps `St` | 11,455 | 11,636 | 13,623 | 21,295 |
| final nodes `Nf` | 3,503 | 3,492 | 4,278 | 6,712 |
| tape joins (`puts`) / bytes | 7,072 / 141,237 | 7,363 / 144,893 | 8,469 / 169,941 | 12,619 / 313,142 |
| bands `B` | 3,553 | 3,540 | 4,338 | 6,788 |
| short / long bands | 1,124.5 / 458.7 | 1,053 / 468 | 1,548 / 568 | 2,750 / 885 |
| LONG visits `Lw` | 7,330 | 7,107 | 9,055 | 12,763 |
| chase pages `P` | 495 | 448 | 710 | 955 |
| RLE1 quartets | 51.6 | 29 | 110 | 1,234 |
| longest word (census, old seal) | 826 | 691 | 1,349 | 8,692 |
| retained-map cycles | 1 | 1 | 1 | 1 |

`bits`: 17 when m ≤ 131,072 (most blocks), else 18 *(inferred from the m distribution)*.

---

## 12. Inferred items and open questions

- The size and span of the queue chunks (number of bytes in use per block) is not measured; the
  `used_chunks` value is not exported.
- The per-block re-zeroing of `cuts`, the one-time zero-fill of `s.rle`, `edges` and fresh
  Buffers' `pre`, and the number of live Buffers are inferred from std `resize` semantics and the
  scheduler. The allocation churn when `capture` swaps an empty dictionary in (a fresh Buffer's
  Program) is also inferred.
- The bytes of distinct long words (`Program.long`) per block are not measured here.
- R1 refusing again after an R0 structural refusal is inferred. On Wikidata no block refuses, by
  the route test.
- That census `words` and `longest` read 0 on the current seal is inferred from the source
  (no run).
- The word semantics (`word(x) = T[pos(x) .. pos(next retained))`) is inferred from the seal,
  mass check and spelling code; the code states the mass identity but not this formula.
