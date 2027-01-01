# Independent technical review and corrections

A separate read-only reviewer examined the baseline and the physical
records before the oracle, then the implementation, raw graph results
and model. This is an exploratory review, with no workstation approval.

* Recount roles using rank-front **and** spelling samples per call. Done
  for every TID in 36 release calls. One previous worker is overhead-only.
  Preserve the original classification in lent.json. For drop, take the
  median of paired differences.
* The reviewer suggested sign cuts on the induced permutation, the
  dependence proof for protected ranks, and a necessary final-block
  test. The oracle implements those cuts with bounded suffixes. The
  reviewer checked the joins, format ranges, disjoint coverage, retry
  liveness and numbers. No material second arm was recommended.
* The review caught missing byte sizes on the non-x1 service diagnostic.
  [Initial diagnostic](data/service.tsv) assigned zero bytes elsewhere.
  [Corrected version](data/service_sizes.tsv) uses independently framed
  and decoded blocks on **all** inputs. Totals and hashes agree with the
  public results. The primary projection already used the exact x1
  sizes repeated for x4 and does not change. The poor single-trace x4
  prediction remains visible. In native.tsv the six call columns now
  say ms explicitly. Raw child JSON uses seconds.
* A case name alone does not establish that a decline occurred. The
  panel case named short-cycle has two complete marked tours. The Rust
  single-block periodic test and the 17 incomplete marked graphs per
  layout on damaged inputs exercise this distinction. The graph flag
  measures coverage before the RLE1 check.
* The overlap factor was calibrated on earlier **wall** gains. Moving
  it before the replay is an assumption. Without attenuation and with
  unchanged LONG service even the unbounded variant misses 20%.
  The held-residual assumption is separate. The pressure table also
  shows the very favorable case retaining only measured drop.
* An address valid for an old u32 is insufficient for a new u64. See
  the explicit counterexample and observer table in CONTRACT.md. The
  executable checker does not alias them.
