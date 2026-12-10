# T115: Open lockstep publication and edge-line reuse

Investigation: `grothendieckian-synthesis--open-lockstep-line-reuse`.
Base: `440cdb3a117fd8fdf58b818e7600d21b1c4eca32`; original census `4bdc83fcd`.

## Frozen question and scope (2026-12-10, before measurement)

Does completed-source cross-segment publication skip expensive-looking edge visits
under Open's actual four-cursor, 16 retained-rank-anchor plan? This is an edge-only
trace census, not a timing measurement, cache simulator, or production adoption.

Use the original unrefined retained graph (L-runs of width <=16 plus primary),
exact words, and completed ordinary-source certificates. The four cursors run
inside one worker, hence one physical core absent migration; they are not four
threads. Anchors are `(primary_rank + floor(k*m/16)) % m`. Segments start in
anchor-index order; a finishing lane takes the next anchor, and exhausted lanes
are swap-removed. One dispatch (ordinary visit or jump) per active lane per tick;
lane-index order resolves publication availability within a tick. This abstracts
Open's startup/tag checks and variable-duration spill code; it preserves anchor
selection, lane refill and the per-worker cache-sharing domain.

Compare ordinary traversal, segment-local certificates, and a shared block table.
A jump must remain in its destination segment and its complete source must have
been ordinarily walked. Audit every skipped rank, successor landing and copied
byte. Sources reset after every jump and at segment boundaries. Publication and
probe counts, dispatches, copied bytes and deferred job counts stay separate.

Pack edges as actual `uint32_t` storage and obtain the 64-byte line from its
allocated address. Record allocation alignment; test all 16 possible aligned
u32 offsets separately if alignment changes a conclusion. Count pair boundary
crossings explicitly. Exact distinct-line reuse is the LRU stack distance (other
distinct edge lines touched since last demand), with unseen separate and >=4096
as an edge-only fully-associative 256-KiB threshold. Four cursor demands share
one stack; a future separate-core variant would require separate stacks.

Report all baseline visits and the baseline visits selected by each skip policy,
split into same/cross-segment donor, alongside the counterfactual distance at
jump issue in the modified trace. Omitted visits do not warm the modified stack.
These answer different questions: baseline classification asks which original
misses were selected; dispatch classification asks what is resident at issue.
No one start distance is assigned to a whole jump.

Decision: report whether cross-segment publication increases the number and
fraction of baseline cold/far visits selected, and whether edge-only miss count
falls. No percentage is a hardware latency conclusion. Keep boundary/cold/far
splits and all cost ledgers even if negative. Finite budget: one implementation,
small exhaustive/generated correctness tests, 233 pinned Wikidata blocks, up to
three diagnostic repairs or alignment/scheduling sensitivity runs; <=2 core-hours.
Production code, i9 queue and T113 remain out of scope. A useful result is a
reproducible census plus explicit physical-measurement handoff.

## Diagnostic amendment after the primary census

Master `c8acabb572` added a serial-text-order 1024-set/4-way LRU model while this
investigation was running. Keep the original fully-associative/distinct-line
results frozen at `5241a2e559`; add the same 1024x4 edge-only model beside them on
the same lockstep trace, with line number modulo 1024 as the set index. This is a
mapping assumption, not recovered physical page addresses. The question is
whether associativity changes the qualitative local/shared difference, not
whether either model predicts elapsed time. Run aligned and offset-60 layouts.
No further parameter fitting or hardware work is admitted by this amendment.
