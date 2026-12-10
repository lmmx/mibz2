# T116: refill certificates with disjoint line supports

Claim: grothendieckian-synthesis--t116-refill-support-bound

## Frozen question and stop rule (10 December 2026, before data)

Base: 6a77f0a84d2e9cb93c20c315baa6df849e63e77d. Read cdc749ef,
adb22ddb and the 13:39/13:55 journal replies. The closest prior result is
`anchor_order.cpp::Schedules::floor`: sum the maximum single-segment extra
fills per cache set. Do not repeat its fixed anchor-order sweep.

Can disjoint line supports add sound refill constraints that the maximum
single-segment bound discards? Budget: one hour, standard-library Python,
finite exhaustive checks, no hardware, no active copy edits. Reject the bound
on any exhaustive counterexample. Report UNSEPARATED for runtime attribution:
a cache-load certificate is not an overlap measurement. No corpus-trained
predictor, layout search, or Wikidata generalisation is attempted.

Freeze checks: independent dynamic-programming paging optimum versus Belady
on all binary traces through length eight; every merge of all pairs of
three-symbol traces of length three at capacity two; a four-way witness with
two disjoint five-line supports, repeated twice, including all 184,756
interleavings; fixed-layout mixed-array K=1 versus K=2 traces with charged
startup, tag setup/restoration, dictionary length and payload loads, lane
refill and retry loads. Separate compulsory loads and refills. Report event
chain cost parametrically, never convert model counts into time. If runtime
exceeds the budget, retain the completed checks and narrow the result.
