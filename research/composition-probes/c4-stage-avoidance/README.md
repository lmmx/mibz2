# Can moving the last instruction pay for 10 GB/s?

**The proposed LF representation fails its price test.** Its generous
screen saves 245.13 core ms against 240.37 required. That leaves only
0.228 cycles per visit to absorb any extra address cost. On the VM
the address operation alone took **2.14× and 2.38×** the compact forward
control in the two layouts. The planning estimate was already 170.17
core ms before this test. No decoder implementation or adoption claim.

The workload is a single fresh 838,800,784-byte whole-output Wikidata
×4 call on published 0.5.42. The old [C4
evidence](https://github.com/lmmx/mibz2/tree/880a799eabb4301ed24dc615050657704afd1b06/research/composition-probes/c4-whole-service)
shows why changing worker service could reach independent writes.
Closing the 8.10 to 10 GB/s gap requires removing about a fifth of wall
time. All throughput numbers below are conditional calculations.

## The change in representation

The release retains thin rows, constructs a compact permutation and
spells each visited code. Instead, keep the thin byte's own occurrence
instruction. Start each step on the **image of the thin rows** under
the stable last-to-first map LF. Where that image crosses a wide run,
follow one representative for adjacent rows whose paths differ only by
a translation. Move the terminal thin instruction back to the entry,
carrying its common prefix. Its old location is dead. Emit these
labels backwards with a raw byte stream and prefix insertions.

This changes both how addresses become available and how the output
is represented. There is no search over an existing permutation, no
packet constructor and no credit for reducing the original thin visit
count. [The proof](FORM.md) covers nonuniform terminal letters,
multiple cycles and the primary byte.

## What decided it

| Check | Result |
| --- | --- |
| Exact sharing on the 928 rank blocks | 729.72 M thick rows reduce to 44.85 M discovery steps in 1.47 M families |
| Separate thick jumps | 219.64 core ms saved even at favourable prices |
| Move the terminal | 245.13 favourable, 170.17 planning. Modelled 9.85–10.06 and 9.24–9.35 GB/s respectively |
| 32-bit format | 20+12 loses 12 primary and 93 guard blocks. 19+13 fits all and needs a dependent lookup |
| Matched M/F address ratio, 95% log-t intervals | D 2.139 [1.798, 2.545] and J 2.379 [2.164, 2.615]. Both lower endpoints exceed the generous 1.138 threshold |
| Independent h06 guard | D 1.911 and J 1.977. No choice of design or parameters from these results |

Direction alone is unresolved. Moving to sparse physical sites and
computing the ordinal correction each impose a large penalty. Even
giving the absolute destination for free leaves a costly layout.
The evidence concerns this representation. General LF first returns
and other ways of obtaining addresses remain separate questions.

## Review path

1. [First price](PRICE-FIRST.md) and [the frozen lookup test](LOOKUP-PLAN.md)
2. [Ledger, schedules and remaining headroom](PRICE.md)
3. [Measurements, guard coverage, errors and memory](EVIDENCE.md)
4. [Portable reproduction and raw file guide](REPRODUCE.md)
5. [Decision at the one-hour review](STOP.md)

The [earlier two-sweep decision](https://github.com/lmmx/mibz2/tree/1812689a95111c8b0d23be76f0966479d05539f1/research/composition-probes/worker-return-cost)
stands. No change to #4233, ordinary streaming, product code, the
workstation queue or i9 usage. This research branch contains the
proof, observer, price, one VM timing series and replay evidence.
