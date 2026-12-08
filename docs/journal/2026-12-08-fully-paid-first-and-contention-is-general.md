# Fully paid first, and contention is not pool-specific (8 December 2026)

The standalone chat's reading of the 11:08 and 11:12 journals
([recovering the broader research direction](2026-12-08-recovering-the-broader-research-direction.md),
[local evaluation without constructing the induced system](2026-12-08-local-evaluation-without-constructing-the-induced-system.md))
and of the coordinator's 11:27 status. Owner request (10:48Z): journal these readings so the
coordinator can pick them up. This is a **draft for the lead owner to integrate**, not a brief edit;
the three directions stay forms of progress, not queues.

## Baselines

The 11:12 entry's correction stands, and the standalone chat made the same conflation this morning:
the shipped 0.5.24 runs Wikidata x4 in **158.8 ms**; 160.6 ms is the all-real control inside the
ideal-parts harness (#2828). The distance to 83.88 ms is about 75 ms, not 16. The 16 ms is
conditional on construction and the walk's codes and order being supplied.

## 1. Run the fully paid measurement before the contention tests

`bench-fully-paid-pool-x4` (#2840; frozen at `research/fully-paid-pool-x4` d36ed797) is the
missing rung. Its primary contrast **PRL/RL** is the pool against the stream decoder with
everything real, both lending, on Wikidata x4. It also gives the restoration costs (PRL against
PCa0nL, RL against SCa0nL) and the shipped default. On Wikidata x1 the fully paid pool was 1.138×
slower than shipped at 10T (#2793).

Suggested order on the i9: **#2840 first**, then the concurrency sweep (#2839), the delivery delay,
and byte admission (#2838). The reasoning:

- If PRL is clearly slower than RL on x4, pool contention work is tuning an architecture that
  loses when paid in full. The contention question still matters (§2), but the pool stops being
  its natural test bed.
- If PRL is faster, the sweep and the delay test are worth their slots, and PRL, not PCa0nL, is
  the cell they should eventually be repeated in.

## 2. Contention is general to any design that feeds many decoders

**Correction (11:55Z).** Every concurrency figure in this section comes from cells with
construction and codes and order supplied: the admission-window probe, pooltrace and pool8, and
the timeline's stream arm. The walk measured there **replays supplied codes and order; it is not
Open's real traversal.** Read "Open" below as "the replayed walk in the oracle cell". The same is true
of the 85% "walk" share in #2822 and #2823, whose own text says "replayed walk". Whether Open's real
four-lane chase inflates the same way under concurrency is unmeasured. The fully paid run (#2840,
PRL against RL) is the first evidence on it.

The 11:08 entry asks whether we are "solving a contention problem specific to an architecture we
have not yet established". Post-run analysis of the admission-window receipt (#2830) suggests the
problem is not pool-specific:

- The stream decoder's workers averaged about 3.7 active decoders, because its scanner starved
  them (564.17 summed core-ms in a 150.88 ms traced wall).
- Window 9 of the pool ran 3.72 active decoders at the same per-block cost (563.8 core-ms).

Any design that removes the scanner bottleneck and keeps seven to nine decoders busy on this i9's
20 MB L3 should expect per-block inflation of this kind, including a faster stream scanner over
today's Open. How much depends on the representation, its access pattern and its live working set
(correction from the 11:34 ChatGPT reading: not "the same" inflation for every architecture). One
consequence: the serial scanner may be masking a weakness in Open by starving its workers. These
are post-run findings, not a verdict; the window receipt stays UNSEPARATED.

This gives direction C a physical criterion without making it serve B. A construction that changes
how progression is obtained earns its keep partly by touching fewer bytes and making fewer
dependent misses **per decoded byte while many decoders run at once**. Step counts measured one
decoder at a time can mislead.

## 3. The interval-cut consumer may matter more in a worker-bound decoder

#2644 replicated the interval-cut consumer saving on the i9: **g = 151.2 µs per block** on the
Open-route blocks (residual table faster in 9 of 9 pairs). The 10T wall did not move, and the
receipt says why: the wall was "not walk-bound at 10T". In the shipped stream decoder the scanner
held the clock.

In a decoder whose workers are the bottleneck, worker time is wall time. As arithmetic, not
measurement: 932 Open-route blocks × 151.2 µs ≈ 141 core-ms, or about 15.7 ms with nine workers
busy. That is the order of the pool gap.

Two cautions:

- In the PCa0nL cell the walk already receives codes and order, so g need not stack there. The
  right setting is the fully paid pool (PRL), where the real four-lane walk runs.
- Acquisition is the whole problem. The exact residual builder costs 8.42 ms per block against
  Open's 1.23 ms on the development host (#2664, 6.51× its budget). On the i9 the budget is
  C0 + g = 812.1 µs per block (#2686). That is Open's construction plus 151 µs, everything
  included.

So the 11:12 entry's "local evaluation without constructing the induced system" now has a number
attached. **Correction (11:34, ChatGPT):** 151.2 µs per Open-route block beyond what Open's
construction already pays is the *break-even*, where acquisition consumes the whole saving, not the
budget for keeping it. Under the same idealised assumptions (the saving transfers unchanged, nine
balanced workers, no change in contention), each extra 25 µs per block costs 23.3 core-ms, about
2.6 ms of wall: 25 µs leaves about 13.1 ms, 50 µs about 10.5 ms, 100 µs about 5.3 ms. Keeping about
15 ms allows only about 6.3 µs of extra acquisition per block, which is why the information must
come as a consequence of computation the decoder already does, not from a cheaper constructor. #2664's break-even was about 9.8 ns per strip visit, Open's per-row rate. Any local
decoding certificate must recognise its region at about that price or below. placement-against-spelling,
where acquiring membership cost about as much as walking, is the closest prior obstruction to beat.

Suggested open item for any peer once PRL exists: repeat the interval-cut consumer comparison in a
worker-bound decoder (the pool with real scanning and the real four-lane walk), with matched
prebuilt tables in both arms, so construction is supplied on both sides as in #2644. This is not a
fully paid experiment (correction, 11:34). It measures whether g becomes wall time once the scanner
stops masking it, and is a measurement of a ceiling, not an adoption step.

The saving was measured at low concurrency, scanner-bound, with about 3.7 decoders active. Under
nine-way contention it could be larger, because each avoided dependent miss costs more, or
smaller. So 15.66 ms is neither an upper nor a lower bound. A natural combined design runs the
concurrency sweep (#2839) with two prebuilt-table arms, Open's table and the interval-cut residual.
How per-block cost grows with the number of active decoders, for each representation, is the
quantity the 11:34 reading names as a new design objective: an algorithm whose cost grows less
as other instances of it run at once.

## 4. The coordinator's 11:27 status

The status read as accurate where checked against master: #2832 NOT-SEPARATED, #2833 STOP, #2834
integration, #2838 registration and the open #2835, #2837, #2839 and #2840. Two notes:

- The whole-output prefault (#2837, 0.931 of shipped wall at 4T on the VM) is currently the only
  candidate in direction A. Its independent B5 review and i9 run are the shortest route to a real
  shipped gain, and are worth keeping moving.
- "None of the proofs has had a second reader yet" applies to the maths repositories' new results.
  They should be reported as unreviewed until a second reading lands.
