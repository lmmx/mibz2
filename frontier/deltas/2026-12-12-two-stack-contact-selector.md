claim: permutation-constructor-golf--two-stack-contact-selector
by: antigravity
outcome: done
evidence: research/permutation-constructor-probes/two-stack-contact-selector/README.md

Scoped STOP on two-stack split-overlap contact-ownership root selection as a cheaper
constructor vs the right-end two-stack reference (`326bdb12618d`, unchanged
`stacks::Reader<8>` writer).

Implemented and verified both a full generalized non-suffix two-stack engine
(`gen_stacks.hpp`: two-ended deque, O(1) birth split-list, signed-shift cycle
feedback $\Delta = U_L - A$, fixed-other subtree-sum Jacobi/GS, exact $O(|C|)$
caterpillar prefix-sum) and a lean rescue (`lean_stacks.hpp`: zero `Contact` vector,
register-only `delta_in`/`delta_out` streaming selector, single-ended fast-path
stack on suffix trees). All 7 modes (including `RandomStress`) passed 18,519 wiring
checks each (129,633 total, 899,998-lap cycles, `Reader<1,3,8>`) under ASan+UBSan;
`lean_stacks.hpp` passed 8,000 ASan+UBSan fuzz checks; all arms matched dense
oracle, `bzip2 -dc`, and block CRC-32 on 37/37 blocks of pinned Wikidata `w00`.

On pinned `w00` (19.8 MB, 2-vCPU Xeon CPU 0, 5 warm repeats, `g++ -std=c++20 -O3`,
writer unchanged), root selection cuts origin mass -41.6..-47.4%, max rounds by 1,
and rules -19.2..-19.9%, yet loses on paid cost at every threshold `t in {0,1,4,8,16}`:
- `t=0`: `ref_right_end` 933.2 ms construct / 1999.0 ms total (1.91 MB) vs
  `lean_subtree_gs` 1423.4 ms (1.525x) / 2407.7 ms (1.204x, 13.15 MB); even vs
  `lean_fast_ctrl` (1291.2 ms), selector adds +195.8 ms vs -63.6 ms saved.
- `t=16`: `ref_right_end` 96.3 ms construct / 817.4 ms total (0.33 MB) vs
  `lean_subtree_gs` 129.5 ms (1.345x) / 822.9 ms (1.007x, 2.44 MB); selector adds
  +21.6 ms vs -7.7 ms saved. Context: 1T shipped `mibz2` Open = 135.95 ms on `w00.bz2`.
- `Reader<8>` packed writes increase +1.3..+1.6% on every threshold (`3.52M->3.57M`
  at `t=0`, `5.08M->5.16M` at `t=16`).

Mechanism: Round 0 holds 63.2% of wires (~73% of construction) with fixed contacts
and tiny split-overlap components (80.6% 1-edge, nontrivial mean 4.01); cutting R0
origin mass -38.9% narrows wide origins without eliminating them (-6.5% R0 origins;
direct count optimization adds only -0.17%), while cross-wire `cur_f`/`cur_b`
lookups cost 2-5x more than downstream savings. No i9 queue handoff.

Utility: 2 — settles two-stack contact root selection with verified generalized
non-suffix engine, lean rescue, causal dissection, and suffix-invariant finding.
