# Writer brief: Copying the same bytes with fewer commands

**Status: ready for editorial review; do not publish.** This is a writer handoff, not a post, implementation proposal or request to reopen a stopped experiment. Prepared 10 December 2026 against `cae52bc5cc3cff0d8d35d90b2b90c19ef5249499`. Finite scope: one coverage assessment and one brief; no new performance measurements.

## The question and the news

**Question:** If a grammar decoder already produces almost every byte by copying, what can a longer copy still improve?

**News:** A longer copy can consolidate many existing writes without adding much copied-byte coverage. On a fixed emission tape, the exact number of commands saved is the number of internal boundaries removed minus the new cuts introduced. That gives a useful, computable objective before a performance experiment: count the commands the new copy actually replaces, then price acquiring it and executing its sources.

The outside reader is a programmer working with compressed data, generated code or command streams. They need no prior familiarity with interval-exchange induction. Explain a grammar as a reusable recipe for byte strings; a tape as that recipe compiled into output-ordered literal writes and copies; and an overlay as a certified longer copy replacing a destination interval. Lead with the worked example below, not the research chronology.

**Proposed title:** “Copy coverage misses the cost of tiny writes”. Alternative: “What a longer copy replaces”. This is a discovery/exposition angle about exact command accounting. It must not be headlined as a decoder speedup or as the failure of one benchmark.

## Worked example: equal coverage, different savings

Take a 16-byte destination window, already scheduled as four four-byte commands. Their earlier sources are separate, so ordinary adjacent-source coalescing cannot merge them. Assume the two candidate overlays below have independently certified, available, non-overlapping earlier sources and reproduce the same bytes. Positions are local to this destination window, not addresses at the beginning of the whole output.

```text
Baseline:       |---- A ----|---- B ----|---- C ----|---- D ----|
Local offset:   0           4           8          12          16

Aligned copy:   |========= 8 bytes =====|---- C ----|---- D ----|
                 one overlay            two surviving commands
                 3 commands total; 50% of the bytes covered

Offset copy:    | A fragment |======= 8 bytes =======| C fragment | D |
Endpoints:      0            2                      10          12  16
                 four commands total; 50% of the bytes covered
```

The second sketch is schematic: redraw it to scale in the article, with exact boundaries at 0, 2, 10, 12 and 16. The aligned overlay `[0,8)` removes the old boundary at 4 and introduces no cuts: 4 + 0 − 1 = **3** commands. The offset overlay `[2,10)` removes boundaries 4 and 8, but introduces cuts at 2 and 10: 4 + 2 − 2 = **4** commands. Byte coverage is identical; dispatch saving is not.

For a sorted, disjoint overlay set, let `t` be the original number of events, `u` the number of distinct overlay endpoints strictly inside original events, and `v` the number of original boundaries strictly inside selected overlays. Before further coalescing:

**hybrid events = t + u − v.**

Draw removed seams as red ticks and added cuts as blue ticks. This explains the identity before introducing symbols. A long overlay entirely within one old copy can make the tape worse by splitting one command into three. Preserve the source offset when clipping: a fragment starting at destination `x` of an original copy from `s` to `d` starts its source at `s + (x − d)`.

## Evidence the writer can use

All links below are pinned to the assessed tree. These are primary arguments, executable checkers and experiment records, not the round-map summary alone.

1. [Tape construction, seam identity and affine-price planner](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/0102-chatgpt.md), §§2–3. Gives the three-pass compilation, exact clipping contract and `t + u − v` identity. With a fixed number of piecewise-affine price bands, it also gives an exact linear-time planner for the stated fixed tape/candidate model. Do not generalise this to arbitrary black-box hardware costs.
2. [First-occurrence tape and seam checker](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-routing-and-spelling/first_open_scatter_check.py) and [affine planner checker](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-routing-and-spelling/overlay_tape_check.py). The first checks 3,000 forests, 39,305 tape events and 24,000 seam identities; the second compares 116,231 enumerated overlay subsets. They test the finite model, not production safety or wall time.
3. [Proxy census and corrected baseline](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/0102-claude.md), with [census code](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/tape_overlay_census.py). On the roughly 200 kB JSON proxy, 95.0% of overlay bytes already fall inside grammar copies. The unbundled tape has 49,484 events; adjacent-source/literal coalescing gives 30,490; overlays plus coalescing give 11,186. These are command counts on an unbundled proxy grammar, not elapsed time and not the shipped W16 writer.
4. [The later W16 comparison and correction](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/0152-chatgpt.md), §§2–3, and [independent replay](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/docs/journal/2026-12-08-exchange/0152-claude.md). After canonical token repeats, adding every context-free chart improves JSON from 5,850 to 5,758 events: only 92 further events removed per 200,123 encoded bytes. The larger unbundled saving cannot be transferred to W16. The earlier statement that a 93%-occupied context pool could only improve the remaining 7% was explicitly withdrawn: occupancy prices acquisition, not where overlays may act.
5. [Physical T91 registration, results and scope](https://github.com/lmmx/mibz2/blob/cae52bc5cc3cff0d8d35d90b2b90c19ef5249499/research/synthesis/cells-birth-interning/README.md), physical readback §§3–5. On standalone eager W16 Cells, the bigram-greedy arm reduces event counts by 60.2% but costs 1.6108× combined induction-plus-writer cycles at one copy and 1.2613× at ten copies on the i9-10900K. This arm also pays birth interning, planning and different source accesses. It is a bounded counterexample to “fewer events means faster”, not a controlled measurement of the seam identity alone. The frozen primary verdict is STOP. Local interning's separate contention reversal belongs to a different story.

## Suggested argument

1. Give the equal-coverage toy example and the answer immediately.
2. Explain why a grammar can copy most bytes yet issue many small commands. Define tape and overlay, including source availability and exact byte/state compatibility.
3. Derive the seam count, then use the proxy census as an observed instance of consolidation rather than new coverage.
4. Replace the tempting speedup claim with the correct paid comparison: unchanged writer, compiled tape, same tape plus overlays; charge construction, certification, planning and source access. Explain that 16-byte inline words erase many of the tiny boundaries before an overlay ever sees them.
5. End on the reusable result: an exact objective helps reject or price candidates, while hardware still decides whether fewer commands cost less.

## What this establishes—and what it does not

- **Established:** exact boundary accounting under the stated fixed-tape and certified-overlay contract; finite checkers agreeing with reference models; observed proxy consolidation with little extra copy coverage; a narrower W16 opportunity; a physical failure of the tested bigram-greedy arm despite fewer events.
- **Not established:** a production change, an end-to-end decompressor speedup, a universal optimum for arbitrary hardware prices, cheap acquisition of exact match lengths, or permission to copy encoded bytes across incompatible RLE1 states. A mathematical event is neither a machine instruction nor a cache miss.
- **Keep units separate:** proxy events per kB, W16 encoded-output counts, cycles for standalone eager kernels, and full-decoder elapsed time are different quantities. Do not blend their percentages or call the JSON proxy the real Wikidata corpus.
- **Do not reopen stopped work by rhetoric:** the exact accounting result survives the stopped implementation. The writer can explain it without advocating that implementation or promising new measurements.

## Coverage and duplication check

Snapshot: `origin/master` at `cae52bc5…`; published-blog tree `e9a587d0550dea87f66769411687df48e40dfb84`. Checked dated post bodies, blog cards, tracked draft/outline/brief paths, current claim text, live hold names, and all 46 open PRs (second API page empty) on 10 December.

The nearest December posts are [Taking a BWT apart](../../../docs/site/blog/2026-12-08-taking-a-bwt-apart.md), about information loss in derived columns, and [A band cap cannot guarantee recompression progress](../../../docs/site/blog/2026-12-09-bounded-bands-and-progress.md), about construction progress and fragmentation. Neither explains emission seams or copy consolidation. [Open returns](../../../docs/site/blog/2026-11-19-open-returns.md) supplies decoder context; it does not teach this tape objective. The open grammar-cut-emission PR concerns parallel emission from cuts and its acquisition cost, not this serial fixed-tape accounting. No matching writer card or draft was found. A source citation alone was not counted as coverage.

This brief owns only `editorial-emission-write-events`. It leaves RLE1 entry templates, compiler lowering of packed links, and the local-interning contention reversal to distinct briefs. Recheck the live corpus and ownership before commissioning a post. No blog card, site file or publication action is created by this handoff.
