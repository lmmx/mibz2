# Second valuation disposition: the trigger fired, but the construction oracle cannot split C0 from E0 on the 4-lane default

- **Date:** 2026-11-30. **Claim:** `permutation-atlas-valuation`.
- **Default baseline:** `origin/master` `69bc1ec026ee9223ef9439fdd7e6a6ba8a1fd4fd`; performance-input fingerprint `81f6127ab8526fbd33be9642468d709fe8ac551c5096bc5bd4fc3ed9ae1c5907`. That is the same fingerprint as the [first disposition](2026-11-30-first-disposition.md), so its receipt analysis still holds.
- **Catalogue change:** none. No price, record or lever is imported. All four targets stay `historical`.
- **New receipts since the first disposition:** none in `frontier/atlas/products/` or `frontier/atlas/constructors/`.

## Why this pass ran

The first disposition named its trigger: "#1743 merged, or a production C0/E0 per-block timer otherwise on master". #1743 merged as `f9bbe8f5`. It gave the construction oracle admitted fixtures and a CI step, and the plan was to read the price's C0 from the `ideal-construction` record.

## What the code says (no timing taken)

Under `ideal-construction` in `Mode::Replay`, `Kernel::try_run` (`src/open.rs` at `69bc1ec0`, the `ic::with_built` branch) emits every recorded block through `walk_slices`. With `predecessor = None` that is `emit`, the serial single-cursor walk over the recorded edges. The production path is `Kernel::walk`. Since #1775 (`d025effb`), it takes `lanes::walk`, the bounded-slab four-lane forward walk, whenever `lanes::fits(wide, words, m, bits)` holds, and falls back to `walk_slices` only when it does not. `lanes::walk` takes `&mut [u32]`: it tags 16 anchor edges with bit 31 and clears them afterwards. A shared, frozen `&Built` therefore cannot be handed to it without a copy, which explains why Replay was left on the serial walk.

Consequences:

1. **On the current default, a C-ideal arm removes construction and also reverts the consumer** to the pre-0.5.23 walk on every block that `lanes::fits`, which is the Wikidata open route. `T_real − T_replay` equals `C0 + E_lanes − E_serial`, not `C0`.
2. **The size of that bias is comparable to g, or larger.** The only software change between v0.5.22 and the candidate `d025effb` is #1775. The release's §3.2 CI open-route diagnostic (Benchmark 46418069640, `mibz2-workers-lazy` 1T, the only CI arm that runs OpenCells; `frontier/deltas/2026-11-30-release-0-5-23-handoff.md` at `69bc1ec0`) measured Wikidata at 0.934 [0.926, 0.943] against v0.5.22. That puts `E_serial − E_lanes` at about 6–7% of 1-worker whole-decode wall on that VM. It is about twice the required saving `g = 0.03·T`. Read with this oracle, a construction-room estimate is biased low by more than the margin the price is meant to test. (The figure is a cross-version whole-decode ratio on a CI VM, not a per-block consumer timing. It sizes the bias; it does not price anything.)
3. **E0 is not exposed anywhere.** `lanes::walk` and `Kernel` are `pub(super)`/`pub(crate)`. No feature-gated timer separates construction from the walk. An external harness can time T (Real) and the biased T_replay, and nothing else.

So no harness at a single master pin can produce a matched C0/E0 without changing `src/`. Re-mirroring Open's stages in an example is what made the band-bipartite controls stale in the first place (first disposition, reason 5). It is not an acceptable route for a current price.

## Smallest next acquisition

The idea claim `construction-oracle-lanes-replay` covers it. Under the research features only, with the default build untouched:

1. **Replay walks the lanes.** When `lanes::fits` holds, copy the recorded `edges[..m]` into the kernel's own `edges` scratch, then `lanes::walk` it. Production writes that same buffer, so the copy stands in for traffic the real path also pays. Report its cost, so the ideal-parts VOID rule (removed-part busy time at most 5%) can judge it. Otherwise keep `walk_slices`.
2. **Per-phase nanosecond counters** around `construct_capped` and `walk` under `ideal-construction`, read the way `replay_stats` is. They give production C0 and E0 per block at the current default, which is the price's first two quantities.
3. **A test** that Replay takes the lanes walk on the admitted fixtures in `tests/ideal_oracles.rs`. The fixtures belong to `ideal-parts-model-renewal`. Coordinate through that claim or its successor, not by editing it under someone else's hold.

Once those land, the four-quantity `f4a` cell from the first disposition can be timed: C0, E0 and T from the production counters, and E from a prebuilt `F4a` fed to the same 4-lane consumer. That still needs an adapter that writes #992's product into the recorded `Built` layout. Charging #992's builder output through `Built` is itself the comparability question for E; settle it in that registration, before data.

**Timing constraints on the change itself.** `src/open.rs` is a performance input of release 0.5.23, which is in final validation (RELEASING §2a: defer merges that change `src/`). It is also inside the live hold `a6b-overlay-dict-rescue` (#1795). Branch work can proceed. The merge waits for publication and for that hold.

## Relevance beyond the atlas

The same defect affects `ideal-parts-model-renewal`'s registered cell: Wikidata ×4, the shipped 8-worker plan, with a C single and C pairs. Its C arm, and every interaction that includes C, would mix construction removal with a consumer regression. Recorded in the new claim's links; the renewal's holder decides how its registration handles it (for example, VOID C arms until replay walks the lanes).

## Next trigger

`construction-oracle-lanes-replay` merged, or any other production C0/E0 per-block timer on master. Do not revalue before then unless a new product or constructor receipt arrives.
