# The one i9 run of the shared frames, 27 December 2026

`bench-frame-pool-i9` at `58b4ce5b`, 19:27 to 19:39 UTC. Verdict **`LAZY_PAGES`**. The result, its limits and the choices it leaves are in
`frontier/deltas/2026-12-27-frame-pool-readback.md` (#4152). The bundle is `frame-pool-i9/run-20261227T192942Z.tar.gz` on `evidence`, sha256
`6c279b34109baf27422dc9a3bb369449cabfadba1ab838fc4f0a18b52b69486a`. There is no second run.

| x4, less master | frames, forecast | measured | #3987, forecast | measured |
|---|--:|--:|--:|--:|
| time, ms | -1.4 (-3.2 to +0.3) | **-9.43** [-9.81, -9.06] | -1.0 (-2.2 to +0.5) | **-2.75** [-3.18, -2.32] |
| read, MB | -180 (-290 to -90) | -258 | +50 (-60 to +160) | +73 |
| written, MB | none made | -363 | none made | -98 |
| faults | -4,800 | -5,106 | -4,200 | -4,699 |

`score.json` is the frozen scorer's output. The scripts are those of the three independent checks; they expect the extracted bundle at the path in each
script. What each found, and did not check, is in `../waves/frame-pool-i9-readback-checks.json`.

## What this corrects in the campaign

- **The simulated line counts held. The price of a line did not.** The replay said 4,587 fewer lines read a block for the frames; the i9 read 4,329 fewer.
  The time was 2 to 7 times what the lines and pages were priced at. With every price at its most favourable the list gives 5.2 and 2.2 ms.
- **Writes were left out of every forecast here.** That is the clearest hole, but this run does not prove it is the cause. It gives two equations
  for at least three prices. Do not take a price for a written line from it.
- **The bound of 10 to 20 ms is not broken, and is no longer safe to quote as a ceiling:** it rests on that price list. Do not scale these gains up to a new one either.
- **"Any change that drops the fill repeats A2" is wrong.** Both arms drop more fill than A2 and both are faster. #3987's also reads more. A2's own loss is unexplained again; its STOP stands.
- **The frames over #3987 were expected to be worth 0.4 ms.** Measured 6.7 [6.3, 7.1].
- Ideas closed on this price list, the compact dictionary among them, are not reopened by this. Each would need its own case.

## What followed

The repaired pool, whose slab is made only when a block first asks for a frame, was a new candidate with its own registration (#4153, #4161). On the i9 it read
`FRAMES` on 29 December: x4 0.927 [0.925, 0.929], -9.04 ms, with `records` 1.27% slower, inside the 1.5% limit. It was merged as #4163 and shipped in 0.5.40.
`frontier/deltas/2026-12-29-frame-demand-repeat-readback.md` and `2026-12-29-frame-demand-production.md` are its record. The verdict above, on the pool as first built, stands.
