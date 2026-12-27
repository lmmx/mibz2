claim: decoder-composition--strip-constructor-lb64-i9
by: claude-code
outcome: done
evidence: PR #4097 at 6ce44e191b332fe85aae8896b459eb7385497588; PR #4101 at 2622ecdb078cb9ca929df0aae9b64ebec7b879c0; PR #4105 at `research/combined-h81-s-lb64-i9`; PR #4111; frontier/deltas/2026-12-26-strip-constructor-lb64-readback.md

# Two unrun i9 comparisons, set against H81 and the LB64 result: ordered J3 is superseded, CRC elision is not

Neither has an i9 result, and none is claimed here. Louis asked for no further attempts on forecasts this small.

## #4097, ordered J3 (W1): superseded, because H81 contains it

W1 stops collecting a second list of bands while the rows are wired, uses the plain wiring loop, and finds J3 by searching the bands in their own order. H81 was built on W1 (`research/stable-strip-positions`, HANDOFF.md) and is now in `src/`.

- **The work W1 removes is gone from master.** Counted on the ten-worker route: before H81 (1e842bc1) the list held 41,827 records over 232 Wikidata blocks and 30,411 over the 136 of h06. On master (2f3ac8b4) it holds none on either. W1's patch no longer finds the code it edits.
- **H81 goes further.** It also places the candidates while the strips are linked. In the same weighted counts W1 is 0.985 and 0.984 of stock on Wikidata (default layout, jcc32) and H81 0.964 in both; on h06, 0.986 and 0.985 against 0.976 in both (#4105, `results/summary.tsv`).
- **Kept from it:** the argument that the two searches agree on malformed columns too, the 14,892 generated search states, and one forecast that stays untested. W1 alone was priced at 0.564 ms of 125.757 ms on x4. The i9 gave H81 whole 0.95 ms, and nothing divides that between W1 and the rest.

## #4101, CRC elision (FIUW8): the build is superseded, the mechanism is not

FIUW8 numbers short words by width class, computes a CRC seed for each word of 129 to 16,384 bytes in the load that also checks it for RLE1 quartets, and leaves those words out of the output CRC. LB64 is the same investigation's later version: same width classes, same seeds, same omission, with cheaper page and bounds handling.

- **The build has a measured successor.** A win was to open a port to runtime dispatch. LB64 had that port and lost on x4: 1.0332 [1.0290, 1.0373] of stock, 1.0411 [1.0369, 1.0452] of its own base. By its authors' last estimate FIUW8 saves less than LB64, 0.356 and 0.114 ms against 0.840 and 0.597.
- **Its joint load has lost its partner.** H81 places the candidates without scanning the spelled words, so on those blocks there is no quartet check for the seed to share. The registration's control, 1e842bc1, predates that.
- **What this does not show.** LB64 lost as a bundle. The run did not say whether width classes, seeds or omission cost the time, and FIUW8 itself was never timed. #4101 has no arm that separates them either.
- **Kept from it:** the inverse-seed proof, the bounds, and the counts: 39.4% fewer output bytes read by the CRC on held-out Wikidata Programs, but 0.1 to 1.4% on four other Wikidata samples, where few blocks fit the width classes.
- **CRC elision without width classes** (its J129 and W65) was built, was exact, and stopped on price: thirteen more instructions on every short copy, modelled at 6.4 to 7.3 ms lost on x4. It has no i9 result. Reopen it with a form that adds nothing to the short copy and shows, at ten workers, less memory traffic or fewer stalls.

**What's next.** #4097 is closed unrun, its branch kept. #4101 stays open as unrun evidence, because its mechanism is neither confirmed nor refuted. No i9 run is planned for either. (Corrected the same day: this record first said that both close.)

incidents: none
