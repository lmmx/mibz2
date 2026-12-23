# Installing finished output pages instead of faulting them (23 December 2026)

**Verdict: STOP. No arm met the rule fixed beforehand, and nothing goes to the i9.** A fresh
`decode_parallel` makes the kernel zero every output page, which spelling then overwrites. I removed
the zeroing and the faults by handing the kernel finished pages. On the VM that is 0.953 [0.915,
0.993] of the shipped time on Wikidata x4 and 1.007 [0.968, 1.047] on distinct blocks. Copying a page
in costs about what zeroing it did, and allocating it costs the same either way.

Research only, from master `0164e72d` (0.5.35). Claim `explore--output-page-install`. Nothing in `src/`
changed. Code, predictions and raw rows:
[research/explorations/output-page-install](../../research/explorations/output-page-install/).
All timings are from a 4-vCPU VM with the direct route forced at 4 workers and 4 KiB faults.

## 1. What was tried

`UFFDIO_COPY` makes an absent page appear already holding given bytes: no zero-fill, no fault, and the
decoder's own stores stay in a small tile. The page is private anonymous memory, so the returned `Vec`
is an ordinary one.

| arm | what is no longer done | what is added |
|---|---|---|
| T | nothing (control) | spelling into a 32 KiB tile, CRC there, an ordinary copy out |
| U | zero-fill and 97% of faults | T's tile, one install a tile |
| S | the retained tape, the dictionary edit that gives a block's length early, the separate CRC, and the older constructor that edit forces | planning settles into its own 900 KB buffer, then an ordinary copy |
| SU | S's list, zero-fill and faults | S's buffer, one install a block |

S is not only a memory change. The early length needs run-length metadata, and collecting it turns
off retained ranks (`src/open.rs`, `try_rank`) and the fused settle. The 0.5.35 changelog says so.

## 2. Results

Ratio to the shipped route, paired and rotated, one fresh process a call, default build:

| arm | Wikidata x4 | 1,200 distinct blocks |
|---|---|---|
| T | 1.019 [0.980, 1.060] | not run |
| U, 24 rounds | 0.953 [0.915, 0.993] | 1.007 [0.968, 1.047] |
| U, tiles of 32, 128, 256, 1,024 KiB, 12 rounds | 0.998, 1.004, 0.990, 1.017, all unresolved | not run |
| S, 14 rounds | 1.027 [0.983, 1.073] | 0.995 [0.955, 1.036] |
| SU, 14 rounds | 0.933 [0.889, 0.979] | 0.933 [0.888, 0.980] |

- **The rule:** an interval wholly below 0.97 on both corpora. U fails on both. SU fails on both by
  about 0.01, though its gain is resolved.
- Ten-round x4 cells taken first read U 0.990, S 0.984 and SU 0.951. SU read 0.942 in the tile run.
- **Against the predictions:** U was predicted at 0.92 and 0.94, which is wrong. SU was predicted at
  0.94 and 0.95, which held. T and S were within their ranges.
- **Exact:** every arm equals one-thread `decode` on Wikidata, text, text x8 and random. With the
  descriptor refused, U's output is still exact. With every install failing, the route refuses and
  leaves the call to its fallback.

## 3. Why installing pages gains so little

In a fill with no decoder, 838.9 MB at 1 thread took 414 ms by faults, 227 ms by installs and 98 ms
into pages already present. At 4 threads it took 220, 153 and 50 ms. So more than a third of the
cost of fresh pages remains even at 1 thread, and most of it at 4. That remainder is allocation,
accounting and mapping, plus a copy in place of the zeroing.

In the decoder less survives. U takes 97% fewer faults, but its system time falls by only 21 to 50 ms
of about 400, and its user time does not fall consistently. This agrees with the i9, where batching
the faults saved 33 to 46 ms of 265 to 298 ms of system time.

## 4. Why SU does not go to the i9

SU's gain rests on S, and the i9 has already judged S's route. In the 0.5.35 release gate the same
change, settling with retained ranks and then copying, made `decode_parallel` about 5% slower
([delta](../../frontier/deltas/2026-12-21-release-0535-gate-b-readback.md)). The VM shows S level. Its
2 MB L2 holds the 900 KB buffer, and the i9's 256 KiB L2 does not. SU would have to win back that 5%
first, and two earlier page-supply arms that gained 6 to 7% on this kind of VM gained nothing there.

## 5. Other boundaries looked at and not built

| boundary | why not |
|---|---|
| MTF straight into construction's first pass | measured on 20 December: the queue scatter moved into MTF costs more than the pass it removes |
| Huffman handing over finished runs | stopped on 22 December, at most 1.8% |
| retained ranks together with the early length | the best remaining one here, and already being built (`research/program-retained-ranks`) |
| finishing order, output residency, front half | held by other live investigations |
| 2 MiB pages for the output | belongs to the output-memory claim; its i9 recipe has not run |

## 6. Limits

- One build, no aligned build, no mutated inputs, no memory limit and no safety review. A STOP does not
  need them; a revival would.
- The VM may price faults, copies and lock contention differently from the i9. U's x4 interval does not
  exclude a gain, but distinct blocks show none.
- `userfaultfd` is also refused by some container profiles, so a fallback would always be needed.

**Reopen** if early lengths and retained ranks are combined and the finish step then still spends a
resolved share on fresh pages on the i9, or on a kernel where installing a page is much cheaper than
faulting one.
