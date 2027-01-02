# Successors to the 1 January findings

A STOP or LOSS ends one implementation, not every finding inside it. Each entry names what follows, what would prove
it wrong, and when to look again. The records it cites keep their verdicts. Written 1 January 2027, 13:45 UTC.
Gains are forecasts unless an interval follows. What happened to each entry afterwards is in the
[14:45 readback](readback-2027-01-01-3.md) and the [2 January readback](readback-2027-01-02.md). Entries added on
2 January are [at the end](#added-on-2-january-2027).

| Finding | From | Successor | Owner's record |
|---|---|---|---|
| Calling-thread decode | high-expansion branch | `bench-one-worker-i9` | [#4244](https://github.com/lmmx/mibz2/pull/4244) |
| Run CRC and deferred expansion | high-expansion branch | the same mechanism with no new `unsafe` | [#4252](https://github.com/lmmx/mibz2/pull/4252) |
| In-memory delivery | `a2b337e89d` | the repaired pool | [#4243](https://github.com/lmmx/mibz2/pull/4243), [#4246](https://github.com/lmmx/mibz2/pull/4246) |
| Streaming: memory traffic | #4233 LOSS | compact decode route | `decoder-composition--sparse-block-open-route` |
| Streaming: concurrency | #4233 LOSS | fewer large scratch sets at once | [#4245](https://github.com/lmmx/mibz2/pull/4245) |
| Capacity doubling | A2 STOP | exact-capacity fix | its own fix, in `src/rle.rs` |
| First writes to output pages | A2 and C4 STOP | admitted 2 MiB output pages | `decoder-composition--output-extent-admission` |
| Rank and wiring work | A1 and C4 STOP | paid ranks sent to their destination | `research/independent-rank-emission-0542` |
| Traversal work | C4 STOP | thin and thick rows walked differently | `research/c4-stage-avoidance` |
| Cost does not transfer between files | B1, B2 STOP | service-cost transfer | [#4247](https://github.com/lmmx/mibz2/pull/4247) |

## Calling-thread decode

- **Evidence:** at 0.5.42 the i9 takes 401.9 ms for `decode_parallel` at one worker on Wikidata, and 228.3 ms for `decode`.
- **Defect:** the branch's single-block test decoded a first block twice, and the change was tied to new `unsafe`. Both are gone.
- **Mechanism:** no thread is started when there is no second block, or no second worker, to use it.
- **Falsified if** Wikidata at one worker is above 0.95, or the short one-block file is not faster at ten.
- **Exposed gain:** Wikidata at one worker 0.50 to 0.64; nothing at ten except short one-block files.
- **Reassess:** 60 minutes after review starts. By 90, queued or held with the reason.

## Run CRC and deferred expansion, without new `unsafe`

- **Evidence:** on two VMs, one-byte and run-heavy streams took 0.30 to 0.70 of 0.5.42's time at `6c064c53e9`, with about half the
  peak memory. Output and errors matched in 13,629 comparisons. Two reviews found nothing unsound by reading.
- **Defect:** it adds a PCLMULQDQ function, and makes `set_len` in `src/whole.rs` trust a count that a safe function returns.
- **Mechanism:** a carry-less product from sixteen integer multiplies on bits spaced four apart, then four table lookups. It
  compiles under `forbid(unsafe_code)` and matches the bit loop on 2,000,000 random cases. On the VM a 259-byte run takes 22.5 ns
  against the bit loop's 89.6. A reviewer measured 37 ns for checksumming the 259 bytes themselves, on a different VM. Whole
  output ends its epoch and appends through `Vec`, so the `set_len` argument stays as it was
  ([`held/`](../../../research/composition-probes/high-expansion-short-streams/held/)).
- **Falsified if** one-byte or runs streams keep less than half of the unsafe version's gain at 1 or 4 threads, or an ordinary file is slower beyond noise.
- **Exposed gain:** one-byte 0.3 to 0.6 and runs 0.5 to 0.8, streaming. Nothing on Wikidata, where no block qualifies. The policy needs
  a primary gain, so it must ship beside one or go to the owner.
- **Must also pass:** `exact_capacity_is_never_reallocated` from the capacity fix. `unrle_bounded` reaches the kernels without `unrle`.
- **Reassess:** at 60 minutes, VM ratios of the safe form against both others. At 90, freeze a registration or stop.

## In-memory delivery

- **Evidence:** at four VM threads, Wikidata 0.860 and x4 0.848 and 0.864 in the two layouts, repaired.
- **Defect:** the hang and the unbounded shelf of `a2b337e89d`, both repaired with tests. No i9 figure yet.
- **Mechanism:** the joined front end, and one worker generation for scan and decode.
- **Falsified if** Wikidata, lent, at ten workers is not faster in both layouts, or memory follows the input's length.
- **Exposed gain:** x4 lent 0.88 to 0.94, or 8.4 to 9.0 GB/s.
- **Reassess:** when its one i9 run is scored.

## Streaming after #4233

Both keep #4233's LOSS and its evidence. Each needs its own registration.

- **Evidence:** Wikidata at ten threads rose from 5.38 to 6.19 GB/s, and the generated pattern file was 9.4% slower.
- **Compact route.** *Mechanism:* blocks with few run records leave the table that writes four bytes a row.
  *Falsified if* `pattern-gen` at ten threads is above 0.60, or a file without such blocks moves more than 3% from #4233's measurement.
  *Gain:* `pattern-gen` 0.15 to 0.40; Wikidata stays at #4233's 0.83 to 0.88.
- **Concurrency.** *Mechanism:* at most four owners for runs of spans under 4,096 compressed bits.
  *Falsified if* service time still rises at low width, or a short tail loses. *Gain:* `pattern-gen` 0.86 to 1.02; Wikidata 0.83 to 0.90.
- **Against each other:** the compact route removes the traffic that the limit only spreads out. If both pass, test them together before
  shipping both.
- **Reassess:** the concurrency rescue stops at 14:20 UTC without a credible result. The compact route at 60 and 90 minutes from 13:15.

## A2: capacity and first writes

- **Capacity.** *Evidence:* a `Vec` of exactly the decoded size can double, and abort under a 64 MiB limit where `decode` succeeds. It happens
  on ordinary text too. *Mechanism:* fill in place when the output fits. *Falsified if* any exact-capacity read still reallocates. *Gain:*
  reliability; no speed claim. *Reassess:* 60 minutes.
- **First writes.** *Evidence:* C4 prices kernel time on output pages at 210.7 of 1,002 core ms on x4. An earlier arm with one first-toucher for each
  2 MiB took 0.875 on a VM, and failed on fragmented memory. *Mechanism:* use 2 MiB pages only when enough free ones cover the whole output.
  *Falsified if* it loses on fragmented memory, or does not gain on x4. *Gain:* up to that arm's 12.5%. *Reassess:* its owner's record.
- **No successor:** reusing a spent buffer already gives 0.80 and 0.79 in the released reader.

## A1 and C4: the price stands

Neither rearrangement is repeated. A1's deferred clears and single writer are worth 0.17 to 0.20%. C4 needs 20.09 ms for 10 GB/s, and one extra pass at
today's wiring price leaves 1.72 to 4.06 ms of saving. A successor has to remove rank, wiring or traversal work, not move it.

- **Ranks to their destination.** *Falsified if* it saves under 5% in either layout. *Gain:* 5% or more of fresh whole output.
- **Thin and thick rows.** *Falsified if* counted work, at C4's prices, does not beat 240.37 core ms before any decoder is written.
- **Reassess:** both belong to other research sessions, at 60 and 90 minutes from their claims (about 13:25).

## B1 and B2: does service cost transfer?

- **Evidence:** B2's replay had 21.16% wall error with carried costs and 5.46% with each trace's own. On the i9 the critical-path model scored PARTIAL:
  2.2% mean at ten workers on held-out files, and 27.4% at worst over 2 to 20 workers, against a 12% limit.
- **Defect:** processor time above one thread is recorded for one file only. An error cannot be split into dearer work and more waiting.
- **Mechanism:** a stage's price depends on the working threads and on the block's path, not on the file.
- **Falsified if** leave-one-file-out processor time is off by more than 3% on average, or 6% at worst, at any worker count. Then no scheduling formula is built.
- **Exposed gain:** none in the decoder. It decides who owns c02's missing 15.6 of 75.6 ms.
- **Reassess:** at 60 minutes, a VM pilot at 2 and 4 threads. At 90, a frozen i9 plan that includes B1's demand recipe, or stop.

## Added on 2 January 2027

Every entry needs its own forecast, review and registration. None is queued.

### Calling-thread decode, inside a faster candidate

- **Evidence:** the i9 LOSS of #4244: 0.754 at one worker, 1.004 [1.001, 1.007] at ten.
- **Defect:** the loss at ten workers, whose cause is not known. Running the same source again would only draw again.
- **Mechanism:** the same change, judged as part of a candidate that makes Wikidata faster at ten workers.
- **Falsified if** the whole is not faster than its base at ten workers in both layouts.
- **Exposed gain:** a quarter of the one-worker call, and half of a short one-block call at ten.
- **Only if** the owner declines the loss as it stands. *Reassess:* when such a candidate is ready to register.

### C4: the trims, kept; drain compaction, stopped

- **Outcome, 2 January 04:35 UTC:** built together in [#4279](https://github.com/lmmx/mibz2/pull/4279), which has no i9 run.
- **Drain compaction (`c4-l2drain`): STOP.** An [independent review](https://github.com/lmmx/mibz2/pull/4279#pullrequestreview-6588052827) timed the changed chase
  alone on real Wikidata links, on a VM: 1.039 to 1.043 a block, where an identical copy read 1.001 to 1.003. The author got 1.02 to 1.05, and two repairs failed.
- **The trims (A0, B, C2): on record** in [#4274](https://github.com/lmmx/mibz2/pull/4274) at `6d92b017`. Alone they are priced at 0.29 to 0.34% of ten-thread
  processor time, under #4279's 0.4% threshold. The earlier 0.3 to 0.8% was their author's forecast.
- **Lesson:** the drain was forecast at 0.5 to 1.5% by counting instructions, and that had the wrong sign. A change to the chase needs the loop timed on real
  links, against an identical second copy, before it is combined with anything.
- **Falsified if** a C4 candidate that includes the trims is not faster than the same candidate without them, in both layouts.
- **Reassess:** when a larger C4 change is ready to register. Check `distinct-40blk` at four workers then: it was 1.078 [1.009, 1.157] on a VM, default layout.

### C4: publish a block's length before its chase

- **Evidence:** `c4-l3d` at `1deead7ce0`. At four workers the blocks written straight to their destination rose from 50.0 to 97.8% on x1,
  and from 0.6 to 96.5% on `distinct-c00`.
- **Defect:** no speed: 1.032 and 1.008 there. The author's account is that the direct route touches the destination's tail twice and then moves codes out of it.
- **Mechanism:** the same early length, with a direct route that does neither.
- **Falsified if** the direct share rises and processor time does not fall on both files.
- **Exposed gain:** not priced. Count the bytes that route copies at ten workers first, and stop under 1% of the call.
- **Reassess:** 60 minutes after that count, 90 at most.

### In-memory delivery at ten workers

- **Evidence:** #4243's LOSS and the wait reasons: the caller's hash sets the pace.
- **Mechanism, forecast and review:** [#4271](https://github.com/lmmx/mibz2/pull/4271) holds them.
