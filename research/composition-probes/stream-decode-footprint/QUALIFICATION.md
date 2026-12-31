# Interface and qualification handoff to #4199

**No combined build or physical run is proposed.** The independent
[screen](TRIALS.md) stopped both candidates. Leave the streaming repair,
its budget, the frozen first LOSS and the upigz priority alone. This is
a technical review of a particular recipe and the integration boundary.
It grants no execution or queue authority.

## Independent check on the pending recipe

Checked [#4199 at f164396a4](https://github.com/lmmx/mibz2/tree/f164396a467b07d4279bc398a60cb9c0d91f29f6)
after the re-pin from 1496b870e. The [registered plan](https://github.com/lmmx/mibz2/blob/f164396a467b07d4279bc398a60cb9c0d91f29f6/bench/cooperative/bench-streaming-8gbs-v2-i9.json)
has digest `8fb0278c66f7e11ffa7fdc62baf0bbf2c35e1269dec8626e809df65060b6ded2`.
Baseline `6cc80349556ddabd13cad65dda0d5d3e386c1ad1` matches the library
and manifests of 0.5.42. That master's example also gained whole-output
competitor arms. Use the registered binary and controls together. Applying
the pinned patch to that baseline reproduced the source identity of
`c03559e47f5eb879d6ca38bd5a15680bc3c3d26b`. All 14 plan source, wrapper
and input digests checked, as did the registered synthetic cases.
[Offline reproducer](plan_review.py) and [record](results/plan-check.txt).
No build or decoder timing for the other investigation.

Two boundary cases for the recipe owner and reviewers to consider
**before** accepting evidence. Both are synthetic. Neither was seen in
the 4,608 successful first-attempt rows. No frozen scorer was edited.

1. [score.py, lines 76–100](https://github.com/lmmx/mibz2/blob/f164396a467b07d4279bc398a60cb9c0d91f29f6/research/composition-probes/streaming-8gbs/i9-v2/score.py#L76-L100)
   accepts an absent `last_byte_s` and falls back to wall in `compare`.
   The registered grid permits absent optional spans. With text T10 EOF
   44 → 48 ms and wall 50 → 49 ms, a faster primary and otherwise
   passing inputs, the scorer returns LOSS. Removing only the 360 text
   T10 spans yields PASS. Require a finite, positive EOF span on every
   sample entering the text guard. If evidence lacks one, withhold the
   guard conclusion. There is no basis to impute it from wall.
2. [ab's phase marks](https://github.com/lmmx/mibz2/blob/f164396a467b07d4279bc398a60cb9c0d91f29f6/examples/ab.rs#L1341-L1345)
   print seconds to six decimals. [Wall](https://github.com/lmmx/mibz2/blob/f164396a467b07d4279bc398a60cb9c0d91f29f6/examples/ab.rs#L2793)
   has four. A true 4.040 ms wall and 4.020 ms EOF become 0.0040 s and
   0.004020 s. The 1 µs tolerance rejects the pair. Independent rounding
   permits up to 50.5 µs of apparent inversion. Check overlapping
   rounding intervals, or use equal precision from the producer. Keep
   genuinely impossible orderings invalid, and never shorten an observed
   EOF time to pass a check.

Changes to scoring or build inputs require a new exact pin, registration
identity and independent review before use. Keep the original receipts
and disposition intact. At this pin `cand-lent-D` calls `mibz2-mem-lent`.
It preloads the entire input and passes a Cursor to the parallel reader.
The ordinary `cand-D` streams from a file. A wall comparison of these
arms includes the source change. `inmem-D` uses `parallel_in_memory`.
Neither control isolates the copy cost of ordinary streaming Read.

## Where the two storage proofs stop

[par_fused.rs](https://github.com/lmmx/mibz2/blob/c03559e47f5eb879d6ca38bd5a15680bc3c3d26b/src/pooled/par_fused.rs#L228-L273)
lends a queue buffer as output. The [rank entry](https://github.com/lmmx/mibz2/blob/c03559e47f5eb879d6ca38bd5a15680bc3c3d26b/src/open.rs#L883-L927)
and the kept-length tour, plus `src/runs/ranks.rs`, compare byte-for-byte
with the first-attempt pin. Both schedules here paid for the **separate**
queue and destination of the released reader. The dependency rule still
applies on the new pin, but the addresses change.

- A Q port needs an initialized, disjoint page area at or above `n+16`
  after the last queue read. Check `end <= out.len() - (n+16)` after
  checking the subtraction. While a suffix page is unread, bound **every
  write**, including expansion, speculative 16-byte short stores and
  settlement shifts. Split borrows and refuse upon crossing. The release
  counts fit by size in 232/232 blocks (up to 513,024 B in 524,288 B
  spare). This does not establish success under the new cap.
- An Overlay port needs the table at `out[used..used+4*m]` only **after**
  the induction tape dies. Check initialization, overflow, alignment,
  capacity and narrow eligibility. Keep `out[..used]` readable through
  the entire wire. The separate arena can hold pages. Only after every
  link read and restoration may output consume the prefix. Of the release
  queue counts, 227/232 fit by size. Blocks 40, 41, 56, 165 and 171 do
  not. These are arithmetic checks only.
- In both cases keep the destination length contract and return the
  actual byte count independently of vector length. Once spelling may
  overwrite queues, the recovery source is the preserved compact symbols
  in the caller. Never wire from spent queues or consume stale padding.
  Recheck checksum, error identity, prefix publication, allocation and
  caller fallback on the exact implementation.

## Only if an independent decoder eventually earns review

This is a design for a future review, with no reservation, ready signal,
claim on the repair's remaining budget or permission to skip upigz.

1. Freeze a common release-equivalent base, the repaired pool alone,
   the decoder alone and the **actual** port on the repaired pool. Pin
   full source identities, patches, manifest, compiler, layout flags,
   harness, scorer, hashes, generated inputs and error witnesses. Check
   each standalone arm against the common base first. Repeat exact bytes,
   failed-source and damage comparisons on the composition. Keep fresh
   output outside the change. Review lifetimes, physical write envelopes
   and streaming capacity including aborts. Check emitted code again.
2. Match ordinary `ab child mibz2` Read in both layouts within each
   randomized, balanced cycle on the i9-10900K, all 20 logical CPUs
   allowed, T10 and T2. Preserve the harness regime, prespin, telemetry,
   intervening load exclusions and exact grid validation. The v2 reference
   uses six arms, two batches of 30 rounds and five complete 12-round
   cycles with a paired log-ratio t interval (df 4). A four-corner
   comparison changes the number of arms. Recompute the cycle length,
   variance, degrees of freedom, prospective sensitivity and cost before
   requesting review. No reuse of v2 critical values by default.
3. Score the decoder increment on the repaired pool directly. Also
   compare combined versus common stock and report the paired interaction
   `log(combined/pool) - log(decoder/stock)`. Preserve both layouts and
   the pooled uncertainty. Require real T10 wall gains in both layouts
   and an upper 95% limit below parity. Report the 8.00 GB/s condition
   separately for each layout using 209,700,196 bytes and unrounded median
   wall (26.2125245 ms). No extrapolated addition of standalone gains.
4. Preserve at least the reference guards for the combined arm versus
   both controls. ×4 and h06 cannot regress beyond noise. Text T10 EOF
   and pattern T2 wall fail above 1.03 with a lower limit above 1. Other
   T10 wall losses beyond noise over 3% through 5% require ≥15% primary
   gain and an explicit trade-off. Greater losses fail. T10 peak RSS over
   1.10 fails and over 1.05 through 1.10 requires the same primary gain
   and disclosure. Keep all inputs and report every guard even on a stop.
5. Require the project's independent exact-head review, current checks,
   experiment authority and available budget before execution. Requalify
   after any change to either side. There is no survivor from this probe.
