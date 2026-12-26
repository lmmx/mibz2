# What does delivery add at the barrier?

26 December. The [team trial](T-CHECKS.md) counts starts and channel
operations. The [earlier traces](RETIRE.md) include the futex calls
of the public binaries on a small VM. The [queue study](WAKE.md)
already looked at broadcasts in the decode pool, using the same
captures. Here ask what the nine retained scanners do before joining
that queue. No fresh capture or timing.

At `a60552acc7de` search `fresh threads`, `parked scanners`,
`FUTEX_WAIT_BITSET_PRIVATE`, `Parker`, `report queue`, `handoff wait`,
`woken worker`, `worker reuse`, `channel parking` and `scope wait`.
Use the verified Rust 1.99.1 source from [the exit study](EXIT.md).

1. Take all twelve direct processes from `retire/all.txt` without
   dropping any. Recheck every trace hash, thread and byte receipt.
   Keep held 256 and ×4 with requests 10 and 20 separate, and keep
   the two layouts and arms separate. In each control the scanners
   are joined before reservation. In T the reports have been received
   before reservation and the assignments are sent afterwards.
2. Check the channel, thread parker and Linux wait operation in
   the pinned library. Inventory private wait-bitset calls on a full
   32-bit expected word, matching wakes of one thread by address
   and participant. Distinguish successful waits from races. A
   successful reply identifies an enrolled waiter, independent
   of whether a context switch occurred. Source attribution still
   depends on the calling paths. Do not infer a time or a delay.
   Keep caller report waits, terminal scope waits, explicit joins
   and pool notifications separate. Do not infer a missing send
   from a missing wait.
3. Predict no worker parker sleeps in any control and one matched
   successful wake from the caller on each T scanner in every case.
   Predict at least seven such wait entries strictly before the
   output reservation per T case. For workers already enrolled,
   expect their waiting intervals to straddle the mapping and
   the caller to wake them after it. Predict at least one parked
   report receive by the caller somewhere across the six T cases
   and zero explicit scanner join waits in T. Count the latter
   using non-private waits by the caller on a child TID before
   reservation. Keep any unavailable or ambiguous association
   unresolved. Cross-check isolated successful, raced, missing
   and contradictory synthetic records.
4. Price the *observed* waking burden at the original screen's
   remaining headroom under ordinary and doubled charges. These
   are break-even **additional** costs above the already charged
   channel paths. Compare to the nine saved launches and zero-cost
   delivery. No change to price, hardware priority, protocol or
   one-attempt limit. No statement about real i9 occupancy from
   trace order.
