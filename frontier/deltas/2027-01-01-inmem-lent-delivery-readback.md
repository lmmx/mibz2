claim: decoder-composition--inmem-lent-delivery
by: claude-code
outcome: done
evidence: `evidence` branch at 7acd94615ddbe7f9c11c98a6c8c67e01ed734564, bench-inmem-lent-delivery-i9/20270101T160202Z-cc7ac4d462c0-batch-0001.tar.gz (sha256 d9acc9acc713de43e28573f228b8b16fd704fa6c07181d7cf8c8928bfe7f2205); PR #4243 at cc7ac4d462c040834178056ab2cce4a940ba63a1 (candidate c72a380fc1b729752381177ad07a28d549843c32); registration digest ac72f9f9f5e1467d80c91de370b0ea3766400d3b7bf9c7859d2b900e5fab0648; independent review 6583705642; scorer output research/composition-probes/inmem-lent-delivery/readback/verdict.json

# The in-memory pool with the joined front end against 0.5.42 on the i9: LOSS

**What was asked:** qualify #4243 once on the i9 for the public in-memory reader, with peak RSS in the verdict, and release only on a valid PASS.

**What I found:** LOSS. At 10 threads, the cell the primary gate reads, Wikidata is not faster beyond noise: 0.994 [0.981, 1.006]. With no gain of 5% there, the frozen rule allows the other files 1.5%, and four cells break it. At 2 threads Wikidata is 14% faster, in both layouts and through both APIs. Both batches completed (25 minutes), the bundle verified and every output hash matched.

Pooled wall time of the lent reader, candidate over 0.5.42, 60 paired rounds in each of two layouts. `Read` was timed in the default layout only.

| file | 10 threads, lent | 10 threads, `Read` | 2 threads, lent | 2 threads, `Read` |
|---|---|---|---|---|
| wikidata | 0.994 [0.981, 1.006] | 1.010 [0.999, 1.021] | **0.858 [0.856, 0.860]** | 0.863 [0.857, 0.868] |
| wikidata-x4 | 0.986 [0.981, 0.992] | 1.001 [0.991, 1.012] | **0.849 [0.846, 0.852]** | 0.861 [0.856, 0.865] |
| **json-x16** | **1.028 [1.018, 1.037]** | **1.047 [1.040, 1.053]** | 0.989 [0.986, 0.993] | 0.980 [0.968, 0.993] |
| **pattern (six blocks)** | 0.991 [0.973, 1.009] | 0.981 [0.929, 1.036] | **1.043 [1.031, 1.054]** | **1.048 [1.019, 1.079]** |

No other file is more than about 2% slower at any cell, and only `records` at 10 threads through `Read` (1.3%) is so beyond noise. The whole table is in `readback/README.md` beside the scorer output. The fifth loss is memory: `records` at 2 threads, lent, 12.3% (3.1 MiB). No file grew by more than 4.1 MiB, and none followed the input's length, so the repair of the original branch's memory fault held.

**Against the forecast:** x4 at 10 threads was forecast at 0.88 to 0.94 of 0.5.42's time, 8.4 to 9.0 GB/s. It took 0.986, 6.81 GB/s against 6.78 in the default layout. `Read` was forecast at 0.90 to 1.00 and took 1.001. Both missed. The 4-thread VM ratios (0.85 to 0.86) held at 2 threads and not at 10.

**Why 10 threads gain nothing:** the work did go away, but the time did not. On x4, lent, default layout, CPU time fell from 845 to 717 ms at 2 threads (0.847 [0.844, 0.851]) with cores busy level at 3.00. At 10 threads it fell from 1,004 to 895 ms (0.894 [0.886, 0.901]) and cores busy fell with it, 9.36 to 8.42. Cores busy is CPU over time from the end of the file read to the last byte; the harness reads the file on one thread inside the wall, 16 ms here, in both builds. The 2-thread reader runs two workers and the caller, and they stay busy, so the saving reaches the wall. At 10 threads 11% of the CPU time goes and almost exactly as much idle time appears. Something other than decoding work sets the pace there. The run has no counter that says whether the workers wait on the window, on the ready-byte cap, on the caller or on the end of the file.

**What the losses are not:** the first attempt on the rank route is not what slows `json-x16`. On a 4-core VM 128 of its 144 blocks are refused, after 18 microseconds each, about 1% of its CPU time. `pattern` never reaches that route. The causes of both are open.

**What changed:** the queue row is retired. #4243 stays unmerged at its pin, with its review, plan, scorer and the two repaired faults. Its ledger row, which carried VM figures, does not land. Nothing is released from it.

**What's next:** two successors, each a new candidate with its own forecast, review and registration. This result is not rerun or waived.

1. **Use the joined front end only at low worker counts.** *Prior evidence:* the 2-thread cells above, and 0.85 to 0.86 at 4 VM threads. *Remaining defect:* `pattern` +4.3 to 4.8% (0.3 ms) and `records` +3.1 MiB at 2 threads, and no i9 sample between 2 and 10. *Mechanism to falsify:* the saving reaches the wall only while cores busy does not fall, so the existing worker-count dispatch can choose the front end, and 0.5.42's path stays at 10. *Expected exposed gain:* 0.85 to 0.87 on Wikidata at 2 threads, which is measured; 0.86 to 0.95 at 4 and 6, which is a guess; none at 10, by construction. *At 60 minutes:* continue only if the cause of `pattern`'s loss is found and removed on the VM. *At 90:* stop without a clean guard set.
2. **Find what the idle cores wait for at 10 threads.** *Prior evidence:* the x4 figures above. *Remaining defect:* 1.6 of ten cores idle while it decodes. *Mechanism to falsify:* one named wait (window, ready-byte cap, caller, tail) accounts for most of the 0.94 cores lost against 0.5.42; counting waits by reason decides it before any scheduling change. *Expected exposed gain:* at 0.5.42's 9.36 busy cores, x4 would take 110 ms with the file read, 0.89 of today's time and 7.6 GB/s. That is a ceiling for this step, not a forecast. *At 60 minutes:* stop if no single wait holds half of it. *At 90:* stop without a change that moves cores busy on a machine with at least eight cores. The critical-path model's thread (#4237) takes this one.

**Caveats:** one machine, one attempt. The busy-core figures come from process CPU time, not from counters.

**Incidents:** the run was queued about two hours after its first review, because the pinned commit first lacked its dry-run recipe and then its queue row, and the site preview waited on GitHub Pages.
