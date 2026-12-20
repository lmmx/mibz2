# Wiring contract and tests

[Patch](https://github.com/lmmx/mibz2/compare/6efb039ecb2ed8d5ecc57b51a078aac3f16a36de...31914c851b187893b5a5c183fd20013fd87c66d1)
at `31914c851b187893b5a5c183fd20013fd87c66d1`. The module
[`width.rs`](https://github.com/lmmx/mibz2/blob/31914c851b187893b5a5c183fd20013fd87c66d1/src/open/flatq/width.rs)
forbids unsafe code. The new dispatch inside the already guarded
AVX2 function calls a safe method. No new unchecked operation or ISA
requirement. This argument covers the input to the existing unsafe
chase. The separate exact-pin review must also assess that boundary.

## From queue to edge

1. The original split path checks the AVX2 capability, sizes, strips
   and nonzero retained count m. The existing pass checks that its
   rounded queue footprint including all guards fits the output and
   m < 16 × 65,536. Only a successful pass reaches the new seal. Each
   byte a owns a contiguous span of thin_cnt[a] initialized u16 slots
   at bases[a]. The stored values are the low halves of its increasing
   global ranks. After the first e × 65,536 retained rows, the cursor
   saved in ep_pos[a][e−1] is the first slot not yet produced. Hence
   ranks between fence e and fence e+1 have high part e. Adjacent
   equal fences carry no ranks. An exact final boundary is harmless.
   No ticket may address padding.
2. Induction, elimination, bottom offsets, dictionary assignment and
   mark are unchanged. The existing nonempty band cuts partition the
   destinations [0,m), and consume exactly thin_cnt[a] ranks in order
   for each a. Each ticket starts at the current absolute slot. Cutting
   at a fence advances both slot and destination by the same amount.
   A cut ending on a fence still uses the old high part. Before
   consuming a slot at a fence, advance past *all* coincident fences.
   Exhausting the recorded fences switches to the u32 maximum sentinel.
   Every emitted piece has positive length, so a positive band
   terminates. The total source index is at most m + 16 × 256 and the
   destination end at most m, both within u32. The output prefix is
   disjoint from the spelling tape. The drain borrows it immutably.
3. Width 1–3 writes offsets 0, n/2 and n−1. Width 4–7 writes the
   first and last four. Width 8+ writes blocks of eight starting at
   multiples of eight below n−8, followed by the last eight. The
   checked source and destination slices cover exactly the ticket.
   Duplicate stores give identical edges and different tickets have
   disjoint destinations. Traversing the three vectors in any order
   preserves the complete mapping. The [Lean proof](https://github.com/lmmx/mibz2/blob/5eef86656cb189afb91dcc378557885a042a9e07/research/lean-bwt/LeanBwt/TicketWire.lean)
   establishes the split and fill results. `wire_of_counters` derives
   reconstruction from nondecreasing ranks and the two bounding
   prefix counts. The original labelled partition is still required.
4. The retained count used to shift codes is the same m passed to
   wiring. The shift is ceil(log₂ m) in 8..20 here. Only a final
   successful `lanes::fits` permits a drain. Every code indexes the
   original dictionary, at most words−1, with no bit set at or above
   bit 31 after shifting. The reconstructed low half OR high epoch
   gives the original rank < m, so no link bit overlaps a code, even
   for one short epoch. `packed_fields` proves the bitwise result and
   the 31-bit bound from this guard. Any provisional truncation on a rejected code
   is discarded. Every destination receives the same labelled edge
   before a walk. The existing downstream safety arguments therefore
   apply to the unchanged mark, permutation and spelling.

## Rejection and reuse

Small tours, non-split input and enabled interval metadata retain
the ordinary band path. The single-pass producer emits either tickets
or bands. It cannot leave a partial band stream in use. A failed
flat-tape attempt deactivates tickets before trying the ordinary
inline representation. A new active seal clears all three vector
lengths and resets overflow. Each queue admits at most 8,192 records
of 16 bytes. The logical payload limit is 384 KiB per worker before
credit for displaced bands, separate from allocator overhead. At the
next record the builder stops appending to that queue and latches
overflow. Both overflow and an incompatible packed layout return to
materialization from the original split stream **before** any edge
write. The scratch vectors contain offsets, no borrowed pointers.
The next seal reinitializes their active state even after failure.
A later tour rejection retains the ordinary retry.

## Verification on the pinned source

* Rust 1.99.1 (58cf8f9c3) only. The format check, Clippy on library
  and tests with warnings denied, warnings-denied all-features check
  and builds of out-scratch-flat, split-flatq, width-queue and the
  trial combination passed. Miri is unavailable on this pinned stable
  toolchain. No Miri result is claimed.
* The combined library suite passed 323, failed zero, ignored eight
  on CPUs 0–3. The separate `wikidata_x4_programs_accepted` test
  confirmed 932 program accepts and identical output to bypass.
* Four unit tests include unaligned storage, reverse destinations,
  nonzero queue base, sentinels, exact, skipped and repeated fences,
  widths 1 through 257 plus 65,537, each queue at and beyond its
  limit, reuse and the packing frontier for every bit width 8..20.
  [mutate.py](mutate.py) rejected all four corruptions in the targeted
  safe tests before any chase. They change the high half, a tail
  offset, the overflow latch and the packed refusal respectively.
* The ignored Wikidata test directly compared 838,800,784 bytes in
  1,724 blocks to libbz2. It counted 3,369,476 tickets in the first
  pass over the 932 eligible blocks. For each eligible block on the
  same scratch it also forced an empty capacity after eligibility,
  checked the full retry output and repeated the normal route.
  All 932 forced refusals and 1,864 ordinary passes agreed.
* [build.sh](build.sh) links a common byte checker against the two
  release libraries. [The file checks](../../retained-rank-transfer/checks/check.py)
  cover eight sources at 1, 4 and 10 threads against Python bz2,
  plus 324 damaged streams including 256 deterministic 1–3 bit
  mutations. Compare the errors, positions and complete delivered
  prefixes. [The block checks](../../retained-rank-transfer/checks/blocks.sh)
  recover all 431 individual members and select 233 admitted blocks,
  testing each original and five corruptions (block CRC and four
  primary changes). Both libraries give identical errors and empty
  output on the 1,165 damaged members.

| Equal transcript | Quantity | SHA-256 |
|---|---:|---|
| Whole files | 24 | `719c73229665d7edea7e68073cbd704a2e8a8a132efcc7a6544044664ddbd501` |
| Damage | 324 | `fa0fa3d2f048044571eeebb62ae3511aef7a89fb52a5ebf46b7457fad00610a3` |
| Delivered prefixes | 11,605,780 bytes | `f7466ba520f2b088f84c61a39915b6defd7c559791ee4713f584789c553a80fc` |
| Recovered members and damage | 1,398 | `c9748800ca431f27f0726736364e82c83599e1d4daf71701668d2776af108176` |

The compiled validator accepted both eight-round ranges, verified
the exact roles and rejected incomplete grids, inconsistent digests,
uniformly wrong digests and invalid readings. A local one-round
full-input smoke test of the registered children returned the expected
identity `8ce2b0adf3117fb8-0000000000042fc4` and 838,800,784 bytes
with positive wall, CPU and high-water RSS in all four arms. The local
times do not enter the transfer estimate. The measurement suite
passed 21 tests including the compiled ordering test, the cooperative
driver passed 19, and the workstation queue passed 12.
