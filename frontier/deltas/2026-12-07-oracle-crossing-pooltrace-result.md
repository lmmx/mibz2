claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: evidence branch oracle-crossing-pooltrace/run-20261207T094420Z.tar.gz (sha256 f1e50115…6d7da, pin ba6faa7d, 7 December 09:44Z; ready-tagged before CI on the owner's instruction, void if Test or Miri fails at the pin); research/composition-probes/oracle-crossing-composition/pooltrace/findings.tsv; the frozen scorer reproduces outcome.txt

**What was asked:** where the pool's time and extra memory traffic go, with the untraced pool as the paired control.
**What I found:** VALID; no flag fires, so the frozen rule names no buffer or window change. Output buffers are reused after the first window (36 fresh, 1,688 reused, none dropped); symbol buffers grow once a worker; finished blocks wait 0.61 ms at the median, 10.5 held on average; workers wait 5.8 ms in all for window slots; the delivering thread is busy 38 of 101 ms. The workers are nearly saturated instead (871 core-ms in about 101 ms on nine). Split from the same timelines: the pool's own Huffman reading costs 149.7 core-ms, the same as the serial scanner's 145.5, but the rest of each block's decode costs 718.4 against the stream decoder's 564.2 core-ms (+27%), with the same kernel, at the same clock, beside 1.6 GB more DRAM traffic. The pool's gap is per-block decode inflation, not buffers, the window or delivery.
**What changed:** findings.tsv and this delta.
**What's next:** a test of the contention hypothesis by one change paired against the pool: the pool with eight workers (the stream decoder's decode concurrency) or per-thread cache and stall counters; if the per-block decode returns towards 0.33 ms with less DRAM traffic, the ninth decoder and co-resident Huffman reading are implicated.
**Caveats:** the timeline's overhead interval is wide (0.999 [0.951, 1.049]) and was flagged PERTURBED by the rule; the inflation is inferred by comparing two runs in different layouts, not paired.

**Ineligible for the formal verdict (7 December 10:25):** Test failed at this pin on formatting checks alone (taplo on Cargo.toml; at ba6faa7d also rustfmt on src/pooled.rs, which stopped the rust job before testing). Under the ready-tag waiver that makes the result ineligible for the formal record, not wrong; the receipts are kept, and the eight-against-nine run at 7e477d58 re-measures it.
