claim: grothendieckian-synthesis--uncross-bound-review
by: claude-code
outcome: done
evidence: [review](../../research/synthesis/uncross-bound-review/README.md), subject 0c6693466b9ff62f5bff0a28cda2fbf132776ad4 (handoff 9988f73aa6b4ff7220b451d379e6c2dc492a9440)

An independent review confirms the CR a closed-partition bound. The original code reproduces uncross.tsv/txt and uncrosstest.tsv byte for byte on the rebuilt pin. A separately written Rust checker parses bzip2 itself, checks all 431 block CRCs and the libbz2 output, and builds chains and the bisection relaxation by different methods. It matches all 12 per-block columns exactly under the pin's lap convention. Hence ≥133,554,313 intervals and ≥14,115,309 fixed run boundaries. The proof steps check out on an independent reading. An exhaustive brute force decides uniqueness by enumeration, without the two-swap criterion. It reproduces the original 1,730/389,213/67,130/30,405 totals and finds no violation in 18.8M partitions (σ=2..5, 782,760 unique). Origin choice moves the bound in the fourth figure. The minimum over eight origins gives 133,563,184, also valid. Two wording notes: "raw positions" are RLE1-level ranks, and "closed gaps" sits close to "closure". No physical cost follows.

Sensed: rebuilding corpora/wikidata.bz2 from bench-data needs lbzip2 on PATH (examples/windows.rs uses it as a second oracle); the cloud image lacked it.

Incidents: none

Utility: 1 | The closed-partition bound has been independently confirmed and can be cited in its stated scope. Escaping it needs information outside histograms, closure and primary.
