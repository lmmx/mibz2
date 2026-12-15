claim: decoder-composition--u8-handover-production
by: claude
outcome: partial
verdict: incomplete
evidence: bench-u8h-adopt-i9-runs/20261215T062018Z-cad805c2070c-batch-0002 (evidence branch; SHA-256 a247d37604c386e491dc19a66f652b54041d11a1a8a35a1ff9d61f20c2710b03; pin cad805c2070c108bed4070a01288c8789a73439d)

**Read back:** the runs guard panel of #3399's i9 adoption confirmation. It is valid: 216 samples, the expected output hash and no errors.
- **Wall:** 1T 0.998, 8T 1.003, 12T 0.986, flat. No guard trigger: no point above 5%, so neither OWNER nor DEFER.
- **CPU:** +1.7% to +2.4%, beyond noise. This is a §2d diagnostic on a 38 kB input that decodes in about 10 ms.
- **A/A:** 8T and 12T are unreadable (0.957, 0.940).

**Verdict: incomplete.** The pattern guard panel is the last of four.

Utility: 1 | Third of four i9 panels: the runs guard shows no wall cost.
