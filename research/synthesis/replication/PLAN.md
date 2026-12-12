# Does the inverse-design ordering result survive integration?

[Convergence questions](https://github.com/lmmx/mibz2/commit/bfa9fbd8d)
and [independent inverse design](https://github.com/lmmx/mibz2/tree/12d5507aaeedc349670b2d10fdbaa901b0cfa8a0/research/inverse-floor)
prompt this checkpoint before more design. Our [four-wide reader](../injections/PROFILE.md)
orders returns with little overall change. The direct tour at width 16
in experiment I on the other branch has **eight** simultaneous reads,
96 segments and a different termination condition. Their 0.8906 timing
was in a single-thread serial scan driver, one copy, against its own
matched control. Was it the complementary variation we needed?

* Rerun their actual driver without code changes, rustc 1.99.1, five
  shuffled measured rounds after validation and a separate 15 rounds.
  Report h=16 mode 1 / mode 0 as primary replication. Read their other
  cells for context and separate changed stages from common stages.
* Integrate just that direct tour on native large-block lane builds
  with immediate ordinary fallback for any refusal. Keep pooled division,
  original finish, delivery and ordered fold. Use matching generic flags
  on both sides and in a second pair use Skylake flags on **both**
  complete builds. No hidden ideal parts. Check every x1 and x4 byte,
  admission, pool fallback and altered inputs. Report extra scratch.
* Run the same original and tour ×4 with 1, 3 and 9 workers, primarily
  3, on the five-vCPU Xeon VM with four-core quota. Fresh processes.
  Use 16 rounds balanced for position at 3 and 8 rounds each at 1 and 9.
  Record wall, fold, and child CPU time. Report median of paired ratios,
  range and how many fall below 1. Wall decisive. Call the scale of the
  original gain reproduced locally only for medians at or below 0.91
  with at least three quarters of trials below 1. Local only, no i9
  inference. Keep all results.
* If promising, test coexistence with sparse diagonal substitutions.
  Otherwise quantify the candidate's direct evaluator saving before
  choosing what to combine.
