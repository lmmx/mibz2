# Refusing after wiring or after recording leaves the next attempt intact

[Decision](RETRY-RULE.md) · [Harness](retry/README.md) ·
[All counts and hashes](results-S/retry.txt)

The original and S agree after deliberately losing work, in both
Rust 1.99.1 layouts. Every reported ordinary block also matches the
earlier transcript. No incorrect output, stale published length,
collector left on, or different work on reuse was detected.
Keep S eligible for its one reviewed comparison.

## The existing matrix

Each entry below counts one arm in one layout. Repeat the same
block on the same scratch after each successful ranks capture. The
five trials are ordinary, veto after graph construction, veto after
writing the tape, veto there plus veto the next runs builder, and
ordinary again. The two intermediate single vetoes used a runs
Program in **all 4,281 cases** apiece, above the 95% prediction.
Every double veto settled the block and none published a Program.

| Input | Ordinary blocks | Ranks captures | Plans including retries |
|---|---:|---:|---:|
| Wikidata | 431 | 232 | 1,359 |
| ×4 | 1,724 | 928 | 5,436 |
| Distinct | 3,532 | 2,928 | 15,244 |
| Held prefix | 256 | 193 | 1,028 |
| Six other controls | 223 | 0 | 223 |
| Total | 6,166 | 4,281 | 23,290 |

This is 17,124 injected refusals and **19,641,717,818** output
bytes compared per build. Each finish starts with the complement
of the reference, so an unwritten byte cannot happen to match.
The [driver](retry/recovery.rs) checks each block against libbzip2,
including CRC, and verifies the ordinary chain. The graph oracle
runs before the injections. The [checker](retry/check.py) requires
the same boundaries, lengths, counts, routes and fallback behavior
across both arms, excluding only the three measurements specific
to S. Within each arm it also requires identical raw records across
layouts and identical first and final observations except the index.

## A real page shortage

The deterministic alternating-window stream adds 256 concatenated
members, 135 normal ranks captures and **94** refusals specifically
where required page bytes exceed the builder budget. Forty-five
of these were completed as literals and 49 through the runs path.
In 93 cases the next ordinary block went through ranks successfully,
above the forecast of eight. The remaining successor, zero-based
175, never entered ranks. It built a runs Program.

When the same injected challenge was applied to those 135 captures,
**126/135 = 93.3%** recovered a runs Program at either single veto.
This is below the 95% rate forecast for the original inputs if
applied here too. The other nine settled instead, eight short and
one long. An ordinary ranks success therefore does not imply a
runs Program is possible. The exact predicate that declined these
nine was not recorded. The double veto settled all 135. Across all
796 plans, another 289,249,792 bytes per build agreed. The added
stream is for correctness and fallback coverage only.
