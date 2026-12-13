claim: decoder-composition--tile-mask-pool-arm
by: claude-code
outcome: partial
evidence: [result](../../research/composition-probes/tile-mask-pool-arm/README.md), [plan](../../research/composition-probes/tile-mask-pool-arm/PLAN.md), 2fb423dbfd3439fc8c6f7aa6f5126ee0ca107478, frontier/model/receipt.json

Before building #3167's handed-off i9 pool arm for Persistent II's fixed-window scanner, I bounded it with frozen paid evidence. The arm does at least as much work on every thread as the ideal-parts oracle `S`, in which scanning is free: 0.9236, −12.26 ms on ×4 at 10T. The paid model prices one MTF/RLE2 stage of worker work at 6.10 ms while the scanner is real, and 16.71 ms once it is free. On the tile record's host class, I re-measured the gathered receiver r = 232.0 ms with #3167's own driver (host check n = 182.3 against 181.3) and MTF/RLE2 m ≈ 443 ms per ×4. At r/m = 0.523 the frozen favourable bound is 9.07 ms; restarting the stock decoder per block gives 9.40 ms. Both exceed 8.03 ms (5%): **ROOM, narrowly.** At the scanner-free price the bound is 3.5–4.4 ms, so the plausible paid gain is 2–6% and a loss remains possible. The first attempt was VOID on its own host check (phases' interleaved scanner stage was 16.8% above), disclosed before a frozen rescue.

After the verdict (observation, not the frozen rule): the paid v0.5.24 whole-block pool PSHL already has no serial scanner. Its workers run the stock Huffman decode themselves, and it measured 0.9645, −5.58 ms against SHL at ×4. Both M variants do at least as much work on fewer workers, so I do not expect either to beat PSHL. The one unpriced respect in which they could differ is the pool's +1.15 GB of DRAM traffic.

Next: do not build the M arm on today's decoder. Reopen it only against PSHL with a stated DRAM mechanism, or once construction is much cheaper: free construction makes the scanner worth 44 ms (`CS/C`), and then a serial issuer binds again.
Utility: 3 | Prices a projection-only handoff with paid evidence and closes it before spending a Rust receiver, a B5 review or an i9 attempt.
