claim: decoder-composition--span-admission
by: codex
outcome: partial
evidence: PR #4245, rescue/bounded-admission, research/composition-probes/span-admission/ at 1001730afd6b098330f422ba4d4380661c153626, source b6e1733f8505860c775bfa73a3b70f9422848e51, prospective digest cec35b804bc9283d28b9c2c8d97d296fd6d18a8de094acd75025da32046725b4

# Two bounded admission rules for #4233

#4233 stays LOSS at 3296d63a88043ac4aedf594cb8c2106e698264b1. #4238 is intact.
The original registration and archive digest are in FORECAST.md. No model changes.
upigz 0.1.6 took its slot first. No physical request, merge or release.

On the 44-block pattern, two versus four versus nine owners gave .234/.198/.086
GB/s at 7.46/16.87/83.22 ms per job and 12.17/24.21/53.67 MiB private scratch.
Logical traffic was 431.2 MB. No DRAM counters. Small periodic blocks gained
at four. A, four fixed owners, lost its VM screen on x1 and text. Retired.
B, frozen at 98e26fb91, admits two to four owners by level for runs of four
short spans and reserves the caller for delivery as wide-job backlog grows.

B cleared the VM screen over nine inputs, two layouts, 4T/2T and twelve rounds.
4T x1 wall D/J .853/.876, pooled .864 [.752,.993], x4 .921 [.866,.981].
Long periodic .861 [.741,1.001], CPU .581, median peak RSS 32.68 → 20.60 MiB.
Short periodic .977. Text wall 1.197 [.982,1.460], last byte 1.205 [.986,1.474]
and CPU 1.272 [1.063,1.522] warrant scrutiny. No resolved 2T loss.
876 output checks and 735 boundary comparisons matched. The differential
record has 19 differences with injected source failures, none on working sources.

**Next** — independent review via decoder-composition--span-admission--review
on #4245. See HANDOFF.md in the evidence directory for exact pins, reproducible
checks, uncertainties, and the sole conditional registration. Require a fresh
verdict before registration and exact registration-head gates afterwards.
Do not rerun A, B or #4233 on VM to change a finding. No gate waiver.

**Incidents:** none
