claim: explore--paid-inversion-climb
by: claude-code
outcome: done
evidence: branch claude/kind-davinci-g6kqat, research/explorations/paid-inversion-climb/{DECISION.md,synth/MANIFEST.md,native/csp/,dead-ends-proposed.tsv}

# Paid inversion climb: 55 priced bodies, one native STOP, and a scoped route STOP

**What was asked:** find materially cheaper exact bzip2 inversion that moves fresh `decode_parallel` on Wikidata
x4 (6.1 GB/s, 135.9 ms) toward 10 GB/s, with a build-free proof-and-cost-guided search, a calibrated price screen
and a narrow native lane, no CI, no i9.

**What I found:** 55 bodies (14 map cells, seed picks from 47 roots, whole-call cells) were priced against measured
0.5.35 prices; every body kept above the bar was independently checked; none cleared the frozen 10.58 ms x1 bar
(3%) at realistic checked prices. The one native body, class-split page spelling, built exact and memory-safe and
passed review, then timed STOP: tier ratio 0.9717 [0.9483, 0.9957] and 0.9847 [0.9659, 1.0040] in two layouts
against at most 0.845-0.916 needed (projected 1.0-3.6 ms x1), because its per-hop table load and capture-time
tables cost +1.9-2.0 VM ms a pass against 0.72 ms priced. Route level, verified by three lenses: on 10t_direct at
ten workers with fresh contiguous output, every examined family at its checked ceiling gives 8.2-9.9 GB/s before
a DRAM-traffic cap (4.121 B/B, 2.709 of it induced scratch refetch) that holds traffic-neutral stacks to 8.23 GB/s.
A limit of the examined vocabulary at measured prices, not an impossibility result; four reopen conditions named.

**What changed:** only files under `research/explorations/paid-inversion-climb/` on the checkpoint branch, plus this
delta. The corrected cost map (call 329.4 ms x1 against a stage model 23 ms high; wire 20.42 measured, chase about
29.2, eliminate 18.2-24.6, first touch 70.2 in situ) and the calibration against #4010's twin-copy phantom (checked
bookkeeping 55.6 / 52.5 against 71.7 measured; the single-stage pricer's 29.4 fails) are in DECISION.md sections 2-3.

**What's next:** the strongest open mathematical premise is that resume ranks are bought by walking (DECISION.md
section 6): a build-free census along the LZ77 parse decides whether copies can reopen. Four i9 handoffs (a user-mode
`rep stosb` no-RFO micro arm; an output-ring residency oracle; an 8-thread out-of-sample cell; EvictOutput x #3940)
are recorded as exact recipes, not requested. Owner decisions: reused output memory, page size and SMT first-touch
helpers (README.md, pending owner decisions). Proposed dead-ends rows: `dead-ends-proposed.tsv`.

**Caveats:** no body has a measured whole-call wall time; VM ratios transfer at 0.40-0.74; c on 10t_direct unmeasured.

**Sensed:** workers sharing `synth/C/scripts/` swept each other's files into their commits; two trees sharing one
cargo target directory can silently yield the other tree's binary (guard in native/csp/REVIEW.md, H1).

**Incidents:** none

**Utility:** 2 | a calibrated, reproducible negative map with corrected prices and a precise open premise; no decoder change.
