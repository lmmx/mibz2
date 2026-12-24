# Code seams of fresh `decode_parallel`, direct (Open) route

origin/master `10ffe9de12b6` (crate 0.5.36, toolchain 1.99.1), read 2026-12-24. This is a read-only map
of source and existing data. Nothing was built or timed for it. Line numbers are at that commit. A
number marked *derived* is computed here from `research/cost-map/results/block-costs.tsv` (233 Open
blocks of `corpora/wikidata.bz2`, x1). Stage milliseconds are the campaign table (README.md, x1 CPU ms,
`direct` route, 0.5.35 profile; whole call 352.7 ms; bar 10.58 ms).

## 1. Call tree

```
lib.rs:1261 decode_parallel(data, threads)
  lib.rs:1275 decode_parallel_direct
    parallel.rs:3684 whole_output_workers_here(threads, Kernels::detect())      -> None => lib.rs:1282 decode_parallel_shaped
    placed/contiguous/budget.rs:54 attempt_budget(data, workers, MAX_OUTPUT=1 GiB) -> None => decode_parallel_shaped
      budget.rs:106 attempt_with
        contiguous.rs:40 candidates            parallel magic scan (workers-1 scoped threads + caller)
        contiguous.rs:459 Decode::new          levels; 1 Decoder, then resize_with(workers) (budget.rs:118)
        budget.rs:11 budget                    capacity estimate, worker cap
        demand_zero.rs:6 try_zeroed(capacity)  the fresh destination (alloc_zeroed)
        loop: contiguous.rs:483 Decode::epoch  (workers-1 scoped threads + caller; Pool)
          contiguous.rs:339 Pool::worker <- contiguous.rs:309 Pool::take
            Work::Plan   -> contiguous.rs:115 Decoder::plan          (per block; Huffman .. chase)
            Work::Finish -> contiguous.rs:219 Buffer::finish         (spelling, CRC, first touch)
          contiguous.rs:372 valid               bit chain, levels, END markers, stream CRCs
        budget.rs:151 dst.truncate(at); budget.rs:152 dst.shrink_to_fit()
```

Inside `Decoder::plan` for an Open block (n >= 65,536):

```
block.rs:709  read_item_compact_with_scratch     scan header, selectors, tables; Huffman -> CompactSymbols
runs.rs:77    takes_runs_compact                 run-route test on the symbols
runs.rs:925   front_compact -> runs.rs:964 -> runs.rs:1121 front_avx2_u8     MTF + RLE2 -> Runs
open.rs:3580  OpenCells::try_program
  open.rs:2276 cap / open.rs:2564 within_cap     admission
  open.rs:696  Kernel::construct_capped::<true,true>   (rle_meta.enabled = true, open.rs:3599)
    open.rs:774  construct_first_slot8           Pass 1 (open.rs:516 process_chunk_slot8_avx2, open.rs:398 take_thick)
    open.rs:880  finish -> open.rs:898 finish_with
      open.rs:1046-1121 image order, rle_meta.first
      open.rs:584  induced_shipped -> out_scratch_flat.rs:406 induced_out_scratch_flat
        out_scratch_flat.rs:487 induced_out_scratch_flat_with::<Narrow>(.., None)
          :497-631 arena (FlatSlice tape, node lists)    :633-705 elimination    :710-870 seal
      open.rs:1316 lanes::fits; open.rs:1331 wire_fwd_edges -> open.rs:2128 wire_fwd_edges_aa
  out_tail_tour/program.rs:50 Program::capture
    interval_rle.rs:387 edited_length            RLE1, as dictionary edits
    program.rs:99 record -> out_tail_tour.rs:967 Arena::chase_pages -> :1606 run_out_u16_const_bits::<17|18,12>
```

Inside `Buffer::finish`: `program.rs:130 Program::finish -> :140 emit -> out_tail_tour.rs:818
spell_program_page -> :773 spell_codes_fast -> :528 spell_inline_long_avx2 -> :465
spell_inline_long_body::<true>` (+ `:380 copy_long_avx2_bl64`), and `crc.rs:51 update_with -> :136
clmul_update` per 32 KiB tile.

## 2. Dispatch, ISA, and forcing the route on this VM

- `whole_output_workers_here` (parallel.rs:3684) returns None if `FORCED` is set (`with_plan`), if
  `threads < from_cores(DIRECT_FROM_CORES = 8).max(2)` (parallel.rs:3611), or if
  `!general_kernels(k)`. Otherwise it calls `whole_output_workers(threads, k, &Machine::here())`
  (parallel.rs:3673). That needs `quota == Unlimited`, `shared_cores(t)` (parallel.rs:3926:
  `logical >= 2*phys`), `threads >= phys` and `phys >= from_cores(8).max(2)`. It returns
  `min(threads, phys)`, which is 10 on the unpinned i9-10900K.
- `general_kernels` (parallel.rs:3565) = `k.avx2 && k.clmul && linux && x86_64`. `Kernels::detect`
  (lib.rs:233): `avx2 = avx2 && bmi1`, `clmul = pclmulqdq && sse4.1 && ssse3`.
- The per-kernel runtime checks inside the route are listed in section 12.
- **This VM** has 4 vCPUs at 1 thread a core, so `shared_cores` is false and `decode_parallel` takes
  `decode_parallel_shaped`, not the direct route. There are three ways onto it:
  1. `parallel::with_general_from(2, || parallel::with_machine(Machine::of(4, 2, l3), ||
     decode_parallel(d, 4)))` gives the real dispatch at 4 workers (parallel.rs:3646, :3492, :3359).
     `with_machine` alone with `Machine::of(10,2,20<<20)` (the test cell, tests/kernel_routes.rs:66)
     admits 10 workers on 4 vCPUs, which is oversubscribed.
  2. `placed::contiguous::decode_direct_within(d, w, usize::MAX, usize::MAX)` (budget.rs:242,
     re-exported at contiguous.rs:886) is `attempt_within` at `w.clamp(1,10)` workers with no
     dispatch. With `reserve = limit = usize::MAX` it is `attempt_budget` apart from the
     reserve-retry. Production decides any refusal (returns `(out, refused)`).
  3. The campaign harness's `mibz2::pic_direct(data, workers)` (paid-inversion-climb/harness/
     README.md) calls `attempt_budget` at exactly `workers` in a staged copy.
- Workers are also capped by `budget()`: 8 if `eof_bits > weight`, else 10 (`MAX_WORKERS`,
  contiguous.rs:24). For x4, eof = 379.4 M bits against weight of about 838.8 M rows, so 10.

## 3. Whole-call skeleton (attempt_with, budget.rs:106)

1. **Magic scan** (`candidates`, contiguous.rs:40).
   - Splits `[0, last_probe(len))` (pooled.rs:126) into `workers` stripes of width
     `ceil(last/workers)` rounded to a multiple of 4.
   - Spawns `workers-1` scoped threads; the caller scans stripe 0.
   - Each stripe calls `find_blocks` (pooled.rs:135) per 64 KiB: `magic_avx2::find_blocks_stride2`
     (magic_avx2.rs:51, B5 kernel `find_blocks_avx2_stride2` at :70, a stride-2 3-byte bloom with an
     exact `read48` confirm) when `atlas-magic-avx2` and AVX2 are present, else the scalar kernel (:146).
   - Output is `Vec<u64>` of candidate bit offsets, concatenated in stripe order. It is refused past
     `MAX_BLOCKS = 16,384`.
   - x4 (= x1 repeated 4 times, byte-verified) gives 1,724 true candidates: 932 Open blocks and 792
     tiny blocks. False positives are possible. A false candidate's plan returns None, which cancels
     the whole attempt. `valid()` also rejects extra candidates.
2. **Levels** (`Decode::new`, contiguous.rs:459): the level is propagated from the last stream header
   (`header_level`, pooled.rs:210). `Kernels::detect()` is called once here.
3. **Budget** (budget.rs:11).
   - Per candidate: `charge = min(ceil(1 MiB * level / 9), span_bytes * e)`, where `e = 4` if the
     block both starts after and ends at a stream header, else 24.
   - `capacity = min(sum of charges, len * 24)`.
   - `weight = sum of min(charge, level * 100,000)`.
   - x4 *derived*: about 932 x 1 MiB + tiny-block charges, so roughly 0.98 GB reserved for 0.839 GB
     written.
4. **Destination** (budget.rs:117): `try_zeroed(capacity)` (demand_zero.rs:6, `alloc_zeroed`), else
   `try_zeroed(reserve)`. Glibc serves an allocation this large with mmap, so pages are zero-filled
   lazily on first write. Untouched tail pages cost only address space.
5. **Epoch loop** (budget.rs:121-149).
   - `Decode::epoch` (contiguous.rs:483) builds a `Pool` over `State.tail = dst[at..]`.
   - It spawns `decoders.len() - 1` scoped workers; the caller runs `decoders[0]`. Each worker is
     wrapped in `catch_unwind`, and a panic or None calls `pool.cancel()`.
   - After the join it requires `!failed`. If `need == 0` it also requires `front == bits.len()` and
     `valid(...)` (contiguous.rs:372). `valid` walks the stream: headers, the BLOCK/END magics at
     exactly the planned bit ends, levels, and the stored combined CRC
     (`combined = combined.rotate_left(1) ^ plan.crc` against the END record).
   - If a block's exact `len` exceeds the remaining tail, the pool stops with `need = len`, and
     `grow_toward`/`reserve_past` (budget.rs:179, :160) enlarge `dst`. Plans and buffers carry into
     the next epoch through `State::rebind`, so nothing is decoded twice.
   - Two thread spawns happen per call (scan and epoch), about 18 threads at 10 workers, more if
     growth adds epochs.
6. `dst.truncate(at); dst.shrink_to_fit()` (budget.rs:151-152) is a realloc that shrinks the mapping.

## 4. Scheduling blocks to workers (contiguous.rs:275-370)

- `State` (contiguous.rs:280) holds:
  - `next`: the next candidate to plan;
  - `front`: the next block to receive a destination;
  - `tail: &mut [u8]`: the unassigned destination;
  - `plans: Vec<Option<Plan>>`, `pending: Vec<Option<Buffer>>`, `free: Vec<Buffer>` (a LIFO);
  - `failed` and `need`.
- `Pool` (contiguous.rs:295) adds a `Mutex<State>`, a `Condvar`, and
  `window = workers * WINDOW_PER_WORKER (4, placed.rs:44)`, which is 40 at 10 workers.
- `Pool::take` (contiguous.rs:309) loops:
  - (a) If `pending[front]` is ready, it takes a **Finish**. When `plan.len > tail.len()` it sets
    `need` and returns None. Otherwise it splits `tail` with `split_at_mut(plan.len)`, advances
    `front` and notifies all. A Finish takes precedence over planning.
  - (b) Else, if `next - front < window`, it takes a **Plan** of `next` with `free.pop()` or a new
    `Buffer`.
  - (c) Else it waits on the condvar.
- `Pool::worker` (contiguous.rs:339):
  - Plan runs `decoder.plan(...)?`, stores `plans[i]` and `pending[i]`, and notifies if `i == front`.
  - Finish runs `buf.finish(dst, k)?` and refuses (returns None, which cancels the attempt) unless the
    returned CRC equals the header's stored CRC. It then pushes the buffer to `free`.
- **Ownership.** Each worker owns one `Decoder` (contiguous.rs:97): `scratch: Scratch<OpenCells>`,
  `scan: ScanScratch`, `syms: SymBuf`. Every Kernel intermediate (queues, strips, arena, bands,
  links) lives there and is overwritten by that worker's next plan. Only the `Buffer`
  (contiguous.rs:80) crosses from Plan to Finish:
  - `program: Option<Box<Program>>`, holding the page links, segments and the dictionary;
  - `pre: Vec<u8>`, the page tape on this route;
  - `runs: Vec<Run>`;
  - `settled_crc`.

  Any worker may finish a block. With 10 workers the planner is likely not the finisher (inferred from `take`, not measured), so the
  tape and dictionary migrate between cores.
- Finishes of different blocks run concurrently into disjoint slices. Plans run up to 40 blocks
  ahead of `front`. A long plan at `front` blocks finishes but not other plans.
- The x4 call is four streams of [233 Open + 198 tiny] blocks.

## 5. The Plan job, stage by stage

### 5.1 Scan + Huffman (41.6 ms; huffman_scan)

- `block::read_item_compact_with_scratch` (block.rs:709), called at contiguous.rs:124 on
  `item_window` (contiguous.rs:106: the bits from 64 MiB before the item, as `stream::Scanner` limits).
  - Header: `read_block_header` (block.rs:558).
  - Selectors, coalesced into `(group, count)` runs, and code lengths. `Huff::fill_lut` (huff.rs:521)
    builds the 10-bit root LUT (`LUT_BITS = 10`, huff.rs:14), packing up to 3 symbols an entry.
  - `decode_runs` (block.rs:280) calls `decode_runs_bmi2` (block.rs:256, target_feature bmi2, safe
    body) when BMI2 is present, then `decode_runs_inner` (block.rs:207), then `Huff::decode_run`
    (huff.rs:735), a 4-lookup pipelined batch.
- Output `CompactSymbols` (block.rs:111): `{crc: u32, orig_ptr: u32, seq_to_unseq: [u8;256],
  syms: SymBuf, eob: u16, max_len: usize}`.
  - `SymBuf` (block.rs:32) is `{bytes: Vec<u8>, pos256: Vec<u32>}`: one byte a symbol. Symbol 256 is
    stored as 255 plus a `pos256` entry, and EOB is implicit at `bytes.len()`.
  - `bytes.reserve(MAX_SYMS = 18,002 * 50 = 900,100)` (block.rs:20, :732) is virtual capacity.
- Scratch: `ScanScratch` (block.rs:153), per Decoder: `runs: Box<[(u8,u16); 18,002]>` (72 KiB),
  `tables: Box<[Huff; 6]>` (about 7 KiB each), `chunk: Box<[u8; 1 KiB]>`, and `patches` (2 KiB).
  `self.syms` is moved in with `mem::take` and moved back at contiguous.rs:156/208. It is lost only on
  a None return.
- Per block (x1 Open): 107,171 symbols mean, 96,414 median, 199,769 max, so `syms.bytes` is 107 KB
  mean. x1 total 24,970,771.

### 5.2 MTF + RLE2 (32.5 ms; mtf_rle2)

- `runs::takes_runs_compact(&b)` (runs.rs:77 -> :96): max_len bound plus windowed RUNA/RUNB share.
  When false the block takes the column path (`mtf::mtf_compact`, contiguous.rs:194; never for
  Wikidata Open blocks).
- `runs::front_compact(&b, &mut s.runs, k)` (contiguous.rs:145, runs.rs:925 -> `front_compact_with_syms`
  :964). It takes `front_avx2_u8` (runs.rs:1121, B5, target_feature avx2,bmi1,bmi2,lzcnt,popcnt) iff
  `front_fast(k)` (runs.rs:309: avx2 && bmi2 && lzcnt && popcnt) and `pos256.is_empty()`, else
  `front_scalar_compact_with_syms` (runs.rs:998). It sets `injective = seq_is_injective(...)`.
- Output `Runs` (runs.rs:145):
  - `runs: Vec<u16>` of `byte << 8 | len`, with `len <= CAP = 127`, in L order;
  - `counts: [u32;256]`;
  - `lit, one: Vec<u64>` symbol bitmaps;
  - `trusted`, `len`, `injective`.

  The fields are private to runs.rs; `records()` gives `&[u16]`.
- Per block: 70,047 records mean, 61,108 median, 185,251 max, so `runs` is 140 KB mean and 370 KB
  max. x1 total 16,320,934 records (32.6 MB written, *derived*).
- Persistent in `Scratch.runs` (lib.rs:468), reused across blocks.

### 5.3 Admission (contiguous.rs:150-161 and open.rs:3590-3597)

- `n >= 65,536` (cfg `out-scratch-flat`) gates `try_program`. Smaller blocks skip it (section 9).
- `OpenCells::cap(records, n, p)` (open.rs:2276):
  - None if `n == 0 || n > 900,000 || p >= n`.
  - If `lazy_counts_admit` (cells_lazy.rs:28: `1/64 <= r/n < 3/20`): `Cap::NONE` when `r/n < 1/10`
    (`OPEN_OUTRIGHT`, open.rs:2213), else `Cap::dense(n)`.
  - Else, if `1/64 <= r/n < 21/100` (`OPEN_BAND`): `Cap::dense(n)`.
  - Else None, which means Segmented.
  - `Cap::dense(n) = {m: min(256,000, 0.27n), strips: 16,384}` (open.rs:2236).
- `within_cap` (open.rs:2564) is pre-run only for dense blocks outside `lazy_counts_admit`
  (`0.15 <= r/n < 0.21`). Otherwise the first pass enforces the cap.
- Wikidata x1 by mtf_runs/n (*derived*): 198 blocks below 0.10, 30 in [0.10, 0.15), 5 in
  [0.15, 0.21). The code comment at open.rs:2204 says 194/233 outright by its own record count.

### 5.4 Pass 1 (34.5 ms; pass1)

- `construct_capped::<INDUCE=true, QUEUE=true>` (open.rs:696) sets `elim_avx2 = k.avx2` and
  `out.resize(n + 16, 0)`, where `out = s.rle` (`Scratch.rle`, lib.rs:465). This is the **work area**:
  n+16 bytes per Decoder, zero-filled only when it grows. `records_injective(recs)` (open.rs:446) is an
  extra branch-free pass over the records, done at open.rs:3602.
- `construct_first_slot8` (open.rs:774), when injective and `limit == LIMIT = 16` (open.rs:2198):
  - Batches of 256 records. The stack holds `[outq::Slot8; 256]` (outq.rs:348:
    `{cur: u32, end: u32}` byte offsets into `out`) and `OutQMeta<CHUNK = 1008, STRIDE = 1024>`
    (outq.rs:357). The meta holds `heads`, `tails`, `ovf_fill`, `cap_thin: [u32;256]`, `in_out`,
    `chunks`, `limit = cap.m`, `over`, and `&mut Spill`.
  - Hot loop: `process_chunk_slot8_avx2::<NO_MARK, NO_EPOCH>` (open.rs:516). Per thin record
    (`w <= 16`) it does **one 32-B store** of the 16 consecutive u16 ranks `m..m+15` (iota by
    `vpbroadcastw + vpaddw`; safe twin `write_iota16`, outq.rs:394) at `slots[a].cur`, then
    `cur += 2w` and `m += w`. The batch hoists the checks for "p not in batch" and "no 65,536-rank
    epoch crossing", which select the specialisation.
  - Cold paths:
    - `OutQMeta::push_slow` (outq.rs:491): new chunk, overflow, epoch cut
      `spill.cuts.push(all_thin)`;
    - `take_thick` (open.rs:398), for `w > 16`, about 5% of runs: merges 127-continuations, splits
      around `p`, and calls `StripState::push_strip`, which writes `edges[3ns..3ns+3] = [from,
      thin_before, (w << 8) | c]` (open.rs:381; `to_field = thin_a` under `retained-ranks`).
- **Outputs**:
  - **ThinQ**: per-byte u16 rank queues in `work[..used_chunks * 2048]`. Each chunk is 2,048 B
    (1,008 usable ranks plus a 16-rank guard). The chunk chain is in `Spill.next: Vec<u32>`, any
    overflow in `Spill.ovf: Vec<u8>`, and epochs in `Spill.cuts: Vec<[u32;256]>` (one per 65,536
    ranks). Head ids are in `Heads {heads: [u32;256], in_out, used_chunks}` (outq.rs:100), and
    `free_offset = min(used, in_out) * 2048` (outq.rs:113).
  - **Strips**: `edges[..3ns]` (u32).
  - `First` (open.rs:322): `{thick_rows, thin, thick: [u32;256], m, mark, mark_byte, runs}`.
  - `ns` and `over`.
- Refusal is `over || f.m > cap.m || ns > cap.strips` (open.rs:729).
- Per block: m = 114,024 mean, 101,980 median, 65,112 min, 231,600 max, so the queues hold
  2m = 228 KB mean of ranks plus chunk slack. ns = 3,240 mean (568..5,264). The cost-map screen
  counts 15,141,602 loop iterations x1 (`stage-pages-data.json`, pass-1), which is about 485 MB of
  32-B stores (*derived*).
- On the QUEUE path, `finish_with` never reads `records` again: they are used only in the non-QUEUE
  wiring branch (`each_run`, open.rs:1346). Records are still needed for refusal fallbacks (section 9).

### 5.5 Image order (finish_with, open.rs:898; part of "arena" 9.8 ms)

- `all[a] = thin[a] + thick_rows[a]` (asserted to sum to n).
- `try_rank = INDUCE && !use_redesign && !wide && !rle_meta.enabled` (open.rs:938) is **false**
  here. Kernel hit `RankSkipProgram`; the retained-ranks build `RankBuilt` never runs on this route
  (tests/kernel_routes.rs:132-185).
- `edges` is grown to `need = arena_words(ns, m) = max(4ns + (4 + 4)(3ns + 3), m)` u32
  (endpoint.rs:647; `nodes_most = 3ns + 3`, :630; `RULE = 4`, :84). It is never shrunk.
  `spelling.reserve_exact(48 KiB)`. `rle_meta.reset()`.
- open.rs:1046-1121: `first = starts(all)` and `write = starts(thick)`. For each strip i in L order:
  `sw[1] += first[a] + thick_seen[a]`, which turns `thin_before` into the absolute image `to`, and
  `image_order[write[a]++] = i`, placed in `edges[3ns..4ns]`. Then `rle_meta.first = first`.
- Result: `hdr = edges[..4ns]` = strips `[from, to, (w << 8) | c]` x ns plus `image_order` x ns.

### 5.6 Arena (9.8 ms; elim_construct)

- `induced_shipped` (open.rs:584) -> `induced_out_scratch_flat` (out_scratch_flat.rs:406) ->
  `induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out =
  work[free_offset..], None)` (:487). `Wide` (6 u32 a node) applies only if `3ns + 3 > 65,536`. If
  it returns None, `induced_inline_short` runs (out_scratch_flat.rs:180).
- **Tape**: `FlatSlice::create(scratch_out)` (:53), the dead tail of the work area after the queues.
  `limit = min(len - 32, FLAT_SPACE = 512 KiB)` (:32). `v[..256]` holds atoms (one byte each). A
  word handle is u32 `(len << 19) | offset`, with an escape value of 8,191. `put(x, y)` (:88)
  concatenates two words, using a 16-B inline copy or a cold memmove.
- **Nodes**: `edges = hdr[..4ns] | arena`. A Narrow node is 4 u32 = 16 B (endpoint.rs:30-56):
  `[side0 prev|next u16 halves, side1 prev|next, width, word]`.
  - Node 0 is a sentinel. There is one node per strip, `(width, flat_atom(byte))` (:551-557).
  - Side 0 is domain order: by `from`, with a gap node of word 0 for each run of retained rows
    between strips (:562-604). The same pass fills `rle_meta.ret_start[257]`.
  - Side 1 is image order: by `to`, with gap nodes, through `image_order` (:608-623).
  - `close(side)` (:1642).
- Per block: 7,738 initial nodes mean (12,835 max), so 121 KiB mean and 200 KiB max of arena. The
  header is 16ns = 52 KB mean. Tape writes: put_bytes 141,237 mean (313,142 max), 7,072 puts mean.

### 5.7 Elimination (32.7 ms; elimination)

- `spirals = widest > CERTIFIED_WIDTH (32,768)` (out_scratch_flat.rs:633, endpoint.rs:104). If true
  it runs `eliminate::<true>` (:1701; spiral contraction by `power`).
- Else `eliminate_plain` (:1763). With `atlas-elim-bm8`, `elim_avx2` and CPU AVX2 it runs
  `eliminate_narrow_bm8_avx2` (:2060, B5; kernel hit `ElimBm8`, which equals OpenConstruct on this
  route). Otherwise it runs `eliminate_narrow` (:1876) or the general `eliminate::<false>`.
- Each step applies one of the four right-end cases of `LeanBwt.WordIET.step`: selfClose, botWins,
  topWins, equal (`research/lean-bwt/LeanBwt/Elimination.lean:162`). The step joins the two tail
  words onto the tape (inline 32-B join; cold `put_cold_bm8`, :2683) and splices the lists.
- Then `assign_bottom(m)` (:1444) walks the surviving bottom list, assigning sealed coordinates.
- Per block: 11,455 steps mean (21,295 max), 3,503 final nodes mean. x1 totals: 2,668,970 steps,
  1,802,974 initial nodes.

### 5.8 Seal (10.8 ms; elim_seal; out_scratch_flat.rs:706-870)

- `LONG_TABLE` has 1,024 u32 dedup slots in the dead `hdr` (:710-718).
- `begin_inline_reset(2048 if n >= 65,536)` (:132, :723) keeps or rebuilds 256 literal codes in
  `inline16: Vec<[u8;16]>` and `lens: Vec<u8>`.
- For each byte a, and each piece in retained-rank order, it pushes `Band::new(k + width, dst, code)`
  (:856). `Band(u64)` (open.rs:82) packs `end:20 | dst:20 << 20 | code:24 << 40`, where `dst` is the
  bottom coordinate plus the in-node offset.
  - Word length 0 gives literal code a.
  - Length 1..15 gives a new inline code, with `arr[wlen] = a`, no dedup.
  - Longer words are copied into `spelling: Vec<u8>` plus a, deduped by `long_hash` (:147), with
    slot `long_slot(start, end)` (open.rs:3020) and `lens = LONG = 255` (open.rs:3017).
- `rle_meta` gets `raw_mass += width * (wlen + 1)` (:739), `suffix_bands` (:758, :836),
  `interior_bands` (:772, :845; a SWAR-u128 test), and `valid = true` (:867).
- Returns `cursors: [usize;256]`, the first band index of each byte.
- Per block: 3,553 bands mean (6,788 max), so 28 KB mean. 1,124.5 short-word bands and 458.7 long
  bands mean, so the dictionary has at most 256 + 1,124.5 + 458.7, about 1,839 codes mean, of 17 B
  each (*derived* upper bound; long words dedup). x1 total 827,858 bands.

### 5.9 Wiring (13.3 ms; wiring)

- `bits = 32 - lzcnt(m - 1)` (open.rs:1302). Blocks: 16 bits x1, 17 bits x186, 18 bits x46.
- `wide = codes - 1 > u32::MAX >> bits`.
- `xor = !lanes::fits(wide, codes, m, bits)` (lanes.rs:52: `!wide && m >= 256 && codes - 1 <=
  (2^31 - 1) >> bits`, i.e. codes <= 16,384 at 17 bits and <= 8,192 at 18 bits).
- If `xor && m >= 65,536` it runs `wire_xor_edges` (open.rs:1816) and sets `predecessor`, so
  `edited_length` and capture refuse.
- Else `wire_fwd_edges` (open.rs:1858). On this route `collect_aa = rle_meta.enabled && valid &&
  !wide` is true, so it runs **`wire_fwd_edges_aa`** (open.rs:2128). This is scalar
  `ReaderOf::wire` (outq.rs:1114) with `fill_fwd_overlap` (outq.rs:674). The AVX2 branchless
  `wire_fwd_edges_plain_avx2` of `wire-branchless` runs only when `collect_aa` is false, so it is
  **not on this route**.
- For each byte a and each band: `edges[dst..dst + span] = (code << bits) | (epoch << 16 | u16 rank)`
  from a's queue in order. It collects `rle_meta.aa_bands` (a band whose successor ranks meet
  `J(a,1) = ret_start[a]..ret_start[a+1]`) and `aa_band_starts[257]`.
- **Links** = `edges[..m]: u32`: 445 KiB mean, 905 KiB max (*derived*). Each band of about
  m/bands = 32 rows is a short contiguous run of stores at a scattered `dst`.

### 5.10 RLE1 on this route: `interval_rle::edited_length` (interval_rle.rs:387; 0 ms in the stage table, it sits inside chase or capture)

- Called by `Program::capture` (program.rs:76) after capture's bounds checks (program.rs:61-74):
  - `m >= 96`, `m <= n <= 900,000`, `root < m`, `bits` in 1..=20, `m <= 2^bits`;
  - `pages = m/256 + 98 < NONE_PAGE`, `pages * 512 <= n`;
  - `codes <= stop = min(u32::MAX >> bits, 65,535)`.
- Requires `rle_meta.valid`, `predecessor` None, `extra` empty, `n >= 5`, `m >= 96`.
- 1. Mass check: `raw_mass == n`.
- 2. For each active byte a: `J(a,2)` inside `J(a,1)` and `J(a,3)` inside `J(a,2)` by binary search
  with single-hop comparisons (`cmp2_single_hop` :176, `cmp3_single_hop` :208) over links and the
  dictionary. A fast negative test uses the aa_bands' `y_first`/`y_last`.
- 3. and 4. Hits `(row, j, letter)` come from the aa_bands, suffix bands and interior bands, at most
  4,096 (else refuse).
- 5. Guard A: no hit in the first 4 bytes from the mark. Guard B: no duplicate `(row, j)`, no
  count byte equal to its letter, no next-door quartet.
- 6. Per hit row x, a **new code** is appended (inline or LONG). Its word is the row's word with each
  count byte replaced by `count` copies of the letter. Only the code half of `edges[x]` is rewritten;
  the target half `e & mask` is untouched, which preserves chase safety (out_tail_tour.rs:987-992).
  `final_n = n + sum(elen - wlen)`; it refuses if any word or the total exceeds 2n, and rolls back
  edits, codes and spelling on refusal.
- Returns the exact post-RLE1 length. No output byte exists yet.
- x1: 12,026 runs and 5,668 extra bytes over 233 blocks (51.6 runs a block mean, 1 to 1,234).
  209,697,662 pre-RLE1 bytes become 209,691,304 output bytes.

### 5.11 Chase (42.6 ms; chase_or_walk): the twelve-lane tour into a page tape

- `Program::record` (program.rs:99) sizes `scratch = buf.pre` to at least `max_pages * 512` bytes
  (`max_pages = m/256 + 98`): 278 KB mean, 513 KB max reserved (*derived*). It then calls
  `Arena::chase_pages(links = edges[..m], root, bits, stop, n = scratch.len(), max_pages, scratch)`
  (out_tail_tour.rs:967).
- **Anchors**: N = 96 (out_tail_tour.rs:13), `at[i] = (root + i*m/96) % m`, evenly spaced in **row**
  space, not tour space. Each anchor's link is replaced by the sentinel `(stop << bits) | a`, which
  is a self-loop. The originals are kept in `initial[96]` and restored after the chase (:1053-1055).
- `bits == 17 | 18` with `chase-wide-const-bits` runs `run_out_u16_const_bits::<BITS, L = 12>`
  (:1606, B5, `.p2align 6`). Other bits (1 block x1) run `run_out_u16_v2_fast` (:1480,
  `LANES = 8`).
- Twelve lanes. The stack holds `state: [u32;12]`, `owner: [usize;12]`, `batch: [[u16;32];12]`
  (768 B), `follower[96]` and `seg_head/seg_tail/seg_tail_len[96]`.
  - Lanes 0..11 start at anchors 0..11 with `state = initial[k]`.
  - **One quantum** (QUANTUM = 32, :15) is `for step in 0..32 { for lane in 0..12 {
    batch[lane][step] = state >> BITS; state = links[state & mask] } }`. That is twelve independent
    dependent-load chains: 384 loads a quantum, each emitting a 16-bit code.
  - After the quantum, each owned lane checks `done = state >> BITS == stop`. The useful length
    `len` is the position of the first `stop` code, or 32.
  - The segment's tail page gets the lane's 64-B batch (`write_u16_quantum32_fast`) or `len * 2` B.
    A new page id `p = num_pages++` is taken when there is none or the tail holds 256 codes
    (PAGE_CODES = 256, U16_PAGE_BYTES = 512; :17-18), and is chained in `next_page: Vec<u16>`.
  - **Page placement**: `page_start(n, p, 512) = scratch.len() - (p + 1) * 512` (:44). The tape
    grows backward from the end of `buf.pre`.
  - On `done`, the anchor hit x gives `id = ceil(((x - root) mod m) * 96 / m)`, checked exactly.
    `follower[part] = id`, and the lane takes the next unstarted anchor or idles. Idle lanes keep
    loading the sentinel.
  - Waste per segment end is up to 31 steps. The tail of the chase runs with fewer than 12 live lanes.
- Ends with `taken == m` (a single cycle, else None) and `trace_cycle(follower)` (:1958), which
  gives the segment order starting at the root. `segments: Vec<(first_page, last_page,
  count_in_last)>` is in final output order.
- Per block: 495.2 pages used mean (306..955), so 248 KiB of tape written. x1: 115,382 pages, 59.1 MB
  of tape written in the Plan and read in the Finish (*derived*). The chase reads 4 B a row of links
  at random: 106.3 MB x1.
- The chase writes **no fresh output**. `buf.pre` is a recycled Buffer allocation (from `free`).

### 5.12 Hand-off (program.rs:85-89)

- `std::mem::swap` exchanges the Kernel's `inline16`, `lens` and `spelling` with the Program's
  `slots`, `widths` and `long`. This is a pointer swap: allocations are reused and no byte is
  copied. `Program.len = end`.
- `try_program` returns `Some(len)`, and Plan returns `Plan {end: bit_pos, level, len, crc:
  b.crc}` (contiguous.rs:156-162).
- Program (program.rs:30): `{len, arena: Arena {next_page: Vec<u16>}, segments: Vec<(u16,u16,u16)>,
  slots: Vec<[u8;16]>, widths: Vec<u8>, long: Vec<u8>}`, boxed in the Buffer.

## 6. The Finish job: spelling, CRC, first touch (127.8 ms = first touch 41.3 + CRC 10.1 + stores 3.6 + spelling proper)

- `Buffer::finish(dst, k)` (contiguous.rs:219) takes the program path (:228-231):
  `prog.finish(&self.pre, dst, k)` (program.rs:130) checks `self.len == dst.len()`, then calls
  `emit` (:140).
- `emit` takes each segment in final order, and each page through `next_page`:
  - `words = 256`, or `count` for the last page.
  - `raw = scratch[page_start .. +2 * words]`.
  - `d += spell_program_page(raw, &mut dst[d..], slots, widths, long, k.avx2)`
    (out_tail_tour.rs:818).
  - When `d - at >= TILE = 32 KiB` (program.rs:13): `sum = crc::update_with(sum, &dst[at..d], k)`.
  - At the end, a CRC of the remainder, then `(d == self.len).then_some(!sum)`.
- `spell_program_page`. Precondition, established by capture: every code is `< widths.len()`, and
  non-LONG widths are at most 16.
  - If `cnt * 16 <= dst_len` it loops `spell_codes_fast` (:773), which with AVX2 dispatches to
    `spell_inline_long_avx2` (:528) and then `spell_inline_long_body::<true>` (:465, B5, loop at
    `.p2align 6`). Per u16 code w:
    - `len = widths[w]`. If `len != 255`, it does an **unconditional 16-B copy** of `slots[w]` to
      `dst` and advances by `len`: 0..16, where 0 is an edited count-only word.
    - Else (LONG), `long_word(slot, long)`. It copies with `copy_long_avx2_bl64` (:380): 16..64 B by
      four overlapping 16-B loads before four stores, more than 64 B by a 64-B loop plus an
      overlapping tail, less than 16 B by a cold memcpy. If the word would pass `end_max`/`limit` it
      returns `ChunkHit::Long`, and the caller copies it with `copy_from_slice`.
  - The final page or pages, where `cnt * 16` exceeds the space left, are copied exactly code by code.
  - Stores overshoot the committed prefix by up to 15 B **inside the block's own slice only**. Later
    codes overwrite them.
- Optional spellers selected inside `spell_codes_fast` under research flags: `spell-xmm8` (:788),
  `spell-literal-prefix` (:794).
- **Fresh output.** `dst` is the block's exact slice of the `alloc_zeroed` destination. Each 4-KiB
  page's first store faults, and the kernel zero-fills it, inside the spelling loop on whichever
  worker finishes that block. x1 output is 209,691,304 B, about 51,195 pages; x4 is 838,800,784 B,
  about 204,786 pages. (The VM ledger saw 205,562 minor faults at 4 workers and priced a fault at
  1.42 us: research/composition-probes/x4-core-ms-ledger/README.md.) Every output byte is written
  once, plus the overshoot.
- **CRC.** `crc::update_with` (crc.rs:51) uses `clmul_update` (crc.rs:136, 4-lane PCLMULQDQ fold)
  for pieces of at least 128 B, else the slice-by-16 table. It reads each 32-KiB tile back while it
  is hot. The block CRC is compared with the header's at contiguous.rs:359. The stream CRC is
  checked in `valid()` after the join.
- Bytes per code: 209,697,662 / 26,567,581 = 7.89 mean. 1,707,792 LONG spellings x1 (7,330 a block
  mean).

## 7. Memory and boundary-crossing intermediates

Per Open block, mean / max (*derived* from block-costs.tsv and the formulas above):

| object | type and location | mean | max |
|---|---|---:|---:|
| symbols | `SymBuf.bytes: Vec<u8>` (Decoder.syms; capacity 900,100) | 107 KB | 200 KB |
| run records | `Runs.runs: Vec<u16>` (Scratch.runs) | 140 KB | 371 KB |
| work area | `Scratch.rle: Vec<u8>`, n+16 (queues, then tape) | 900 KB | 900 KB |
| ThinQ ranks | u16 in work chunks of 2,048 B | >= 2m = 228 KB | >= 463 KB |
| strips + image order | `Kernel.edges[..4ns]` u32 | 52 KB | 84 KB |
| arena nodes | `Kernel.edges[4ns..]`, 16 B a node | 121 KiB | 200 KiB |
| word tape | work[free_offset..], at most 512 KiB | 141 KB | 313 KB |
| bands | `Kernel.bands: Vec<Band(u64)>` | 28 KB | 54 KB |
| dictionary | `inline16: Vec<[u8;16]>` + `lens: Vec<u8>` + `spelling: Vec<u8>` | about 31 KB + long words | |
| links | `Kernel.edges[..m]` u32 (len = max(arena_words, m), never shrunk) | 445 KiB | 905 KiB |
| page tape | `Buffer.pre: Vec<u8>`, reserved (m/256+98)*512, used pages*512 | 278 / 248 KB | 513 / 489 KB |
| output | slice of the `alloc_zeroed` Vec | 900 KB | 900 KB |

- **Crosses Plan to Finish** (in the Buffer, between workers): the page tape (2 B a retained row plus
  page slack), `Program` (segments of at most 96 x 6 B, `next_page` of about 1 KB, the dictionary by
  swap), and the `Plan` scalars in `State.plans`.
- **Stays with the planning worker**, dead after Plan: symbols, records, queues, strips, arena, tape,
  bands, links.
- **Crosses stage boundaries inside the Plan**:
  - Syms to Runs: CompactSymbols, which also persists to `Plan.crc` and `orig_ptr`.
  - Runs to Pass 1: `&[u16]`, `p`, `cap`.
  - Pass 1 to finish_with: `First`, `ns`, `Heads`, queues in work, `Spill`, strips in edges.
  - finish_with to the arena: hdr, `thin`, the tape area, `rle_meta.first`.
  - Seal to wiring: `bands`, `cursors`, the dictionary, rle_meta.
  - Wiring to capture: `edges[..m]`, `rle_meta` (aa and suffix/interior bands, ret_start, raw_mass),
    the dictionary, root, bits.
- Per-worker hot set per block is about 1.1 to 1.4 MB at mean (queues + tape + links + records +
  symbols). That fits the VM's 2 MiB L2 but is 4 to 6 times the i9's 256 KiB L2. With 10 workers
  plus up to 40 in-flight page tapes (about 10 MB) it is of the order of the i9's 20 MiB L3. This is
  a *derived* transfer caveat, not a measurement.
- x1 traffic (*derived*):

  | traffic | size |
  |---|---:|
  | symbols written, then read | 25.0 MB |
  | records written, then read twice (injective check and Pass 1) | 32.6 MB |
  | Pass-1 iota stores | about 485 MB, mostly L1-resident chunks |
  | ranks written, then read by wiring | 53.1 MB |
  | strips | 12.1 MB |
  | nodes | 28.8 MB |
  | tape | 32.9 MB |
  | bands | 6.6 MB |
  | links scatter-written, then chased at random | 106.3 MB |
  | page tape written by the chase, read by spelling | 59.1 MB |
  | 16-B dictionary slot reads | 425 MB, L1 |
  | fresh output stores | 209.7 MB |
  | CRC re-read | 209.7 MB, hot |

## 8. The deferred interval tour, in one place

The deferred interval tour is qbase (#3481), ported in 0.5.33 and kept since: the module docs are
interval_rle.rs:1-6 and program.rs:1-2, and frontier/deltas/2026-12-17-bwt-interval-rle1-tilecrc-spell-readback.md
reports 160.49 to 146.76 ms on the i9 x4. **Deferred** means:

1. In the Plan job, right after construction, the planning worker computes the block's exact
   post-RLE1 length (`edited_length`). It does this by interval search on the retained rows and edits
   the dictionary, so that the words spelled already contain the RLE1 expansion.
2. The same worker chases the tour while `links` are in its cache. It records only the u16 code
   sequence, as 512-B pages linked into 96 segments in final order.
3. The pool can then carve the block's exact destination (`split_at_mut(len)`) as soon as the block
   reaches `front`. In the Finish job, any worker spells the pages straight into the destination and
   folds the CRC tile by tile.

**Interval** means RLE1 is resolved on the J(a,k) row intervals of the retained first-return
structure. It is never a pass over output bytes.

Consequences:
- there is no pre-RLE1 buffer;
- there is no RLE1 or CRC pass over a staging copy;
- each output byte is written once;
- only the tape, 2 B a row, crosses workers.

The price is the tape write and read, the cross-core migration of tape and dictionary, and the
capture checks.

## 9. Fallbacks

Each case below is followed by what it costs.

- **Dispatch None.** `decode_parallel_shaped` runs (lib.rs:1282): the StreamDecoder plus
  `whole::assemble` (whole.rs:122) with `whole::Shape::for_input` (whole.rs:59). That is copier
  threads and 1-MiB pieces, with first touch on the copiers.
- **Whole attempt None.** Causes:
  - any plan returning None: a parse error, a false candidate, `br.overran()`,
    `ptr >= n`, `rle::plan` error, column-path length mismatch;
  - a Finish CRC mismatch or None (`d != len`);
  - a panic in any worker;
  - a thread spawn failure;
  - `valid()` false;
  - allocation failure;
  - `need` past `limit`.

  Production then decodes the **whole input again**. The partial destination is discarded; with
  `attempt_budget` the bytes already written are wasted.
- **try_program refusal**, with the block still on the direct route. Causes: cap None or
  `within_cap` false (the block goes to `invert_and_unrle_runs`, then Segmented); construct over the
  cap; XOR wiring (`predecessor`); a capture bound; an `edited_length` decline (mass, guards, more
  than 4,096 hits, more than 2n, code overflow); `chase_pages` None (multi-cycle, page overflow).
  Then contiguous.rs:165-191 runs `OpenCells::invert_and_unrle_runs` (open.rs:2671) **into
  `buf.pre`**:
  - `try_run_with_settle` (open.rs:1496) **reconstructs** with `construct_and_record` (rle_meta off,
    so the retained-ranks build runs). Then `tour.try_walk_settle` (out_tail_tour.rs:904) chases,
    spells and settles RLE1 and CRC (settle-v6) into `buf.pre`. The result is `FinishedCrc`, and
    Finish copies `pre` to `dst` (contiguous.rs:220-226).
  - `Err` goes to `invert_runs` (possibly a third construction).
  - `NotApplied` goes to `walk` (open.rs:1759, lanes.rs) and then `rle::plan` (rle.rs:420; `Run =
    (u32, u8, u8)`, rle.rs:327). Finish does the RLE1-expansion copy with CRC per 64-KiB tile
    (contiguous.rs:247-271).

  So a refusal costs about one more construction, plus a staging write and a copy. On Wikidata x1
  there are none: tests/kernel_routes.rs:172-180 asserts `ProgramCaptured == OpenConstruct ==
  RankSkipProgram == ElimBm8`, `RankFallback == 0`, and SettleV6 not run. That test runs at
  `Machine::of(10,2,20 MiB)` with feature `kernel-hits`.
- **n < 65,536** (792 tiny blocks of x4, 35.6 KB in total) goes straight to
  `invert_and_unrle_runs`, or to the column path (`mtf_compact` with Segmented `invert`/
  `invert_in_place`), then `rle::plan`. Finish is a literal CRC plus copy, or an RLE1-expansion copy.
- `lanes.rs` (4-lane forward walk, 16 anchors, 4-KiB slabs) is **not** on the Program route. It is
  only the `NotApplied` walk, and the `fits` predicate.

## 10. Seams where a research body can replace a contiguous span (in a copy)

The rules every body inherits:
- (R1) Plan must know the exact output length before Finish, because `take` carves `len` bytes.
- (R2) Only the Buffer crosses to Finish. Kernel state is per worker and is overwritten by its next
  plan.
- (R3) Finish must return the true CRC of exactly `len` bytes.
- (R4) A body that refuses inside `try_program` costs one reconstruction (section 9). A body that
  makes `plan` or `finish` return None costs the whole call.
- (R5) Malformed input must still produce production's exact result or error, which the fallback
  supplies.
- (R6) New unsafe code needs B5.

| seam | insertion point | body gets | body must produce | x1 ms (direct) | notes |
|---|---|---|---|---:|---|
| RawRuns -> Syms | contiguous.rs:124 (`read_item_compact_with_scratch`) | bit position, level, `ScanScratch` | `CompactSymbols` plus end bit; `overran` | 41.6 | the scan's candidate bits are fixed upstream |
| Syms -> Runs | contiguous.rs:145 (`front_compact`) | `CompactSymbols` | `Runs` (private fields: the body goes in runs.rs) | 32.5 | |
| Runs -> ThinQ+Strips | open.rs:715 (`construct_first_slot8`) | `&[u16]`, p, Cap, work, avx2 | `(First, ns, Heads, over)`; queues in work; `Spill.next/ovf/cuts`; `edges[..3ns] = [from, thin_before, (w << 8) \| c]` | 34.5 | queue layout (CHUNK 1008/STRIDE 1024, epochs) is fixed by wiring unless wiring is replaced too |
| Syms -> ThinQ+Strips | a new `try_program` arm at contiguous.rs:150-164 | `CompactSymbols`, n, p | as above, plus the record count for admission | 67.0 | records are dead after Pass 1 on this route (5.4) **except** for refusal fallback, which needs `s.runs` (regenerate from symbols on refusal). Prior record: `mtf-fold` STOPs (frontier/dead-ends.tsv) |
| Strips -> Bands | out_scratch_flat.rs:428 (`induced_out_scratch_flat_with::<Narrow>(.., None)`), **not** `induced_rank_edges` | `edges[..4ns]` = strips with absolute `to` plus `image_order`; `thin`, n, ns; tape area `work[free_offset..]`; `rle_meta.first` | `cursors[256]`; `bands`; dictionary (256 literals first, inline 1..16, LONG slots); `rle_meta.ret_start/raw_mass/suffix_bands/interior_bands/valid`; `stats.{open_nodes, steps, spirals}`; `edges` length at least m | 53.3 (arena 9.8 + elim 32.7 + seal 10.8) | capture refuses without exact rle_meta (raw_mass == n, guards) |
| Bands+ThinQ -> Links | open.rs:1331 (`wire_fwd_edges` -> `_aa`) | queues, Spill, Heads, bands, cursors, bits | `edges[..m] = (code << bits) \| succ`; `rle_meta.aa_bands`, `aa_band_starts` | 13.3 | must not set `predecessor` |
| Links -> Tour | program.rs:84 (`record`) / out_tail_tour.rs:967 | `links` (after the RLE1 edits), root, bits, stop, `buf.pre` | page tape, `next_page`, `segments` in order; `taken == m` single-cycle check | 42.6 | runs in Plan, on links that are hot in cache |
| Tour -> Output | program.rs:140 (`emit`) | tape, segments, `next_page`, dictionary | dst bytes, CRC | 127.8 (floors 55.0) | fresh-output floors: first touch 41.3, CRC 10.1, stores 3.6 |
| Links -> Output | `capture` + `emit` together | links, dictionary, rle_meta | len (at Plan time), bytes + CRC (at Finish) | 170.4 (#4010: 159.9, 104.9 after floors) | see below |
| whole Plan | contiguous.rs:115 `Decoder::plan` | data, bit, level, Buffer | `Plan {end, level, len, crc}` plus a Buffer that `finish` understands | about 225 | everything else reused |
| whole Finish | contiguous.rs:219 `Buffer::finish` | Buffer, dst | CRC | | |

Two constraints govern **Links -> Output**:
- (a) Segment output offsets are unknown until every earlier segment is chased, because word lengths
  vary. Lane-parallel spelling straight into final positions therefore needs either a tour
  intermediate (today's tape, 2 B a row each way) or a second pass. Exact per-segment byte lengths
  would need a counting chase.
- (b) A Finish-side chase would need the links in the Buffer. `mem::swap(Kernel.edges, buf.links)`
  would move them without a copy, as the dictionary already does. The Finish worker would then read
  445 KiB a block of links that it did not write (cold on the VM; on the i9 links exceed L2 in any
  case).

The campaign harness (`harness/stage.py`) stages a body as single-match patch scripts on a
`git archive` copy and times `pic_direct`. Any seam above is a patch to the named function in that
copy.

## 11. How #4010 staged and timed a body

Source: research/explorations/synth-operation-holes/body/stage.py and pair.rs.

`stage.py COPY v1|v2` (54 lines):
- It asserts that `COPY` is not the repository (`root != here.parents[3]`, :7).
- It copies `nested_v{1,2}.rs` to `src/open/endpoint/out_scratch_flat/nested.rs` and `pair.rs`
  beside it.
- `once(path, old, new)` is idempotent and asserts exactly one match, so drift fails loudly. It adds
  `mod nested; pub mod pair;` after `mod retained;` (:17).
- It patches **`induced_rank_edges`** (out_scratch_flat.rs:455-485, the call with
  `Some((m, thick))`). It inserts `let t = pair::before(n, m, thin, thick, &self.edges[..3*ns]);`
  before the shipped `induced_out_scratch_flat_with::<Narrow>`, and `pair::after(t, n, m, thin,
  thick, bands.map(|b| b.0), &self.inline16, &self.lens, &self.spelling, self.rle_meta.enabled)`
  after it (:18-45).
- It makes `out_scratch_flat`, `endpoint` and `open` pub (:46-47).
- It writes `examples/nested_pair.rs`, which calls `pair::drive(&data, rounds)` (:48-53). The build
  is `cargo build --release --example nested_pair`.

`pair.rs` (117 lines):
- A thread-local `State` holds the body, a copy of the strips, the per-round `[shipped_ns, body_ns]`,
  and counters.
- `before` copies the retained-rank strips `[from, thin_before, (w << 8) | c]`. If
  `(block + round) % 2 == 0` it runs the body first, `Nested::run(n, thin, thick, &strips)` timed
  with `Instant`. Then it starts the shipped timer.
- `after` stops the shipped timer, and runs the body second on odd parity. This alternation cancels
  the warm-cache advantage of going second.
- In the check pass, `after` expands both band lists row by row into `(dst, code)` and asserts
  equal `dst` and equal word bytes (looked up in each dictionary). It also sums the body's work
  counters.
- `drive` makes one checked decode, then `rounds` timed decodes, all via **`crate::decode`**: the
  sequential route, where `rle_meta.enabled` is false, so the RK seam is reached (`meta false` is
  printed). It prints the medians and the paired ratio median [min, max] over rounds.
- Results (results/body-timing-vm.txt, VM, one thread): shipped 42.860 ms against body 84.228 ms,
  ratio 1.9708 [1.8706, 1.9876] (v1); v2 2.1030. STOP.

What a direct-route version must change:
- Hook `induced_out_scratch_flat` / `_with(.., None)` at out_scratch_flat.rs:406-447 (the classic
  hdr with absolute `to` plus `image_order`), not `induced_rank_edges`, which this route never calls.
- Check the `rle_meta` outputs (`ret_start`, `raw_mass`, suffix and interior bands, `valid`) as well
  as the bands. A mismatch there silently costs a reconstruction per block.
- Drive through `pic_direct` or `decode_direct_within`. Thread-local accumulation then needs per-thread
  aggregation, or 1 worker.
- The census crate (`synth-holes-census`, a path dependency on mibz2, bins
  adjacent/hops/nested/twins/twinscreen) rebuilds L outside the decoder with the public
  `stream::Scanner` + `mtf::mtf` (census/src/main.rs:6-31) and strips with `census/src/strips.rs`.
  Its links are a reconstruction, not the decoder's `edges`. On this route those carry RLE1-edited
  codes after capture.

## 12. Feature flags and ISA requirements

Cargo.toml:60-68 defaults:
- `atlas-elim-bm8` (AVX2 elimination; on this route);
- `atlas-magic-avx2` (scan; on this route);
- `atlas-settle-v6` (fallback only on this route);
- `out-scratch-flat` (required: the Program route, the OSF tape in work, `try_program`);
- `par-fused` (not on this route);
- `retained-ranks` (changes the strip field to `thin_before` and adds the RK path, which is skipped
  here);
- `worker-kernel-stack` = `chase-wide-const-bits` (on: the 12-lane chase), `elim-v6b` (a no-op
  alias), `spell-inline-long` (on: emit's speller), `wire-branchless` (compiled, but its AVX2 plain
  path is bypassed here, 5.9).

Off-by-default flags that would change this route if enabled:
- `elim-pair33` (alternative elimination plus `assign_bottom_pairs`);
- `spell-xmm8` and `spell-literal-prefix` (alternative spellers in `spell_codes_fast`);
- `a6b-endpoint-redesign` (`use_redesign` collects no rle_meta, so every capture would refuse and
  fall back);
- `atlas-elim-v6c`;
- `ideal-construction`: the `keep_interval` hook in `construct_capped` (open.rs:710-713) is
  reachable from `try_program`; Record/Replay (`construct_and_record`, open.rs:1695) is not;
- `kernel-hits` (diagnostic counters);
- `trace`.

Inert or unreachable here:
- `atlas-fused-seal-wire` (`try_fused` requires `!rle_meta.enabled`);
- `split-flatq`;
- `mtf-fold`;
- `scan-oracle`: it substitutes only when the scanner skipped the decode and `ideal::current_block`
  is set, and `placed/` sets neither.

Build: release profile with `codegen-units = 1`, `lto = "fat"`, `debug = "line-tables-only"`
(Cargo.toml:290-293). The JCC-32B layout uses `RUSTFLAGS="-C
llvm-args=-x86-branches-within-32B-boundaries"`.

ISA requirements:

| kernel | requirement | gate |
|---|---|---|
| route dispatch | AVX2 + BMI1 + PCLMULQDQ + SSE4.1 + SSSE3, Linux x86-64 | parallel.rs:3565 |
| magic scan | AVX2 | pooled.rs:137 |
| Huffman | BMI2 | block.rs:290 |
| MTF front | AVX2 + BMI1 + BMI2 + LZCNT + POPCNT, and no symbol 256 | runs.rs:309, :973 |
| Pass-1 iota | AVX2 (`k.avx2`) | open.rs:516 |
| elimination | AVX2 (`elim_avx2 && detect().avx2`) | out_scratch_flat.rs:1779 |
| wiring | scalar | |
| chase | scalar loads; x86-64 inline asm is alignment only | |
| spelling | AVX2 | out_tail_tour.rs:787 |
| CRC | PCLMULQDQ (`k.clmul`), pieces of at least 128 B | crc.rs:54 |

AVX-512 (present on the VM) is unused.

## 13. Findings that matter for pricing

1. The direct route runs neither retained-ranks nor settle-v6, and it uses the scalar AA-collecting
   wiring. The stage prices of the pooled and streaming routes do not transfer one to one.
2. RLE1 costs no pass over bytes here. It is `edited_length` inside the Plan, and the CRC is the
   only post-spelling read.
3. The chase writes a recycled tape, not fresh output. Fresh output is written exactly once, by
   spelling in the Finish job, which is also where all first-touch faults land.
4. A per-block refusal costs a second construction, a staging write and a copy; a plan or finish
   failure costs the whole call. Any body must keep its refusal rate near zero on held-out blocks.
5. The records (`Runs`) are dead after Pass 1 on this route except as refusal insurance.
6. #4010's staged seam (`induced_rank_edges`) is never reached by `decode_parallel`. Its body
   timings were on the sequential route.

7. The cost map's wiring row (stage-pages-data.json, wiring) attributes the gap between
   `10t_direct` and `10t_stream` (399.4 M cycles at IPC 1.02 against 235.7 M) to contention and
   demand-zero pressure. The code shows a second cause: the two routes run **different wiring
   kernels**. `10t_direct` runs scalar `wire_fwd_edges_aa`, because `collect_aa` is true; the
   streaming and pooled routes run retained-ranks and the AVX2 `wire_fwd_edges_plain_avx2`. Even if
   the whole cycle gap were the kernel, it would be worth at most about 13.3 x 164/399 = 5.5 ms x1
   (*derived*), below the bar alone.
8. The cost map's spelling row lists `evacuate_to_edges_u16` (30.64% of codes) and 8-KiB settlement.
   Both belong to the settle routes. On the direct route the tape lives in `buf.pre`, apart from the
   destination, so nothing is evacuated or settled. Per-code spelling prices measured on
   `spell_direct_settle` do not transfer to `emit` unchanged.

## 14. Not covered

- `whole.rs` internals (fallback only).
- `mtf.rs` column path, `rle.rs` `find_runs`/`plan` kernels, `bwt.rs` Segmented.
- Huffman `decode_run` internals (huff.rs).
- `magic_avx2` internals.
- `front_avx2_u8` internals.
- `process_chunk_slot8_avx2` and `eliminate_narrow_bm8_avx2` instruction-level bodies.
- The full `outq` slow paths (`wire_fwd_slow`, `cursor_init`).
- The `cmp2_single_hop`/`cmp3_single_hop` and suffix/interior hit-finding details.
- `trace_cycle` internals.
- The `lanes.rs` walk.
- `try_walk_settle`/`PageSettlement` (fallback).
- The cost-map price derivations.
- Measured run-time Kernel capacities, and per-block `used_chunks`, dictionary code counts and LONG
  byte totals: these are formulas or upper bounds above, not measurements.
- Thread-spawn and lock costs.
- `shrink_to_fit` behaviour at x4 size.
- No timing of any kind (forbidden on the shared VM).
- No Lean proof was re-checked.
