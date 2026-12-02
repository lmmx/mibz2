# Affine repetition counts on absorbing bands

## Frozen question and budget (before execution, 2 December 2026)

Source baseline: `ed9ce09139c2015fc86a993a9ee80ada61a710e8`.
Primary source: `frontier/atlas/products/2026-12-02-stopped-return-composition.md`.
Its unit-rotation obstruction needs linearly many *translation* bands after
absorption, even with identical labels. Test a changed representation, without
changing that frozen result: bands permit either a constant map or a translation,
and label a source x by W^(c*x+d) for one shared nonempty byte word W. Track an
independent affine original-step count. No expanded orbit transcript is stored.

Decision rule: accept the operation as an exact scoped primitive only if the
band-only composition matches a row oracle for destinations, ordered bytes,
repetition counts and original steps; reject malformed domains/images/counts.
Prove its refinement formula and test it. Test whether the absorbed unit rotation
can be squared on n=10^12 using at most three bands per intermediate without row
materialisation. Preserve a linear-fragmentation counterfamily for arbitrary
permutations; do not infer a general constructor bound or decoder speedup.

Frozen falsifiers: all total maps on n<=3 paired with every total map of the same
size; deterministic zero/variable/multibyte shared-word labels; 1,000 seeded
piecewise-affine compositions through n=128; all permutations and nonempty
anchor sets through n=5 against direct stopped traversal; unit rotations through
n=128 and a symbolic trillion-row case; malformed fixtures; and the alternating
distance single-cycle family through n=128. Associativity is checked by row
semantics, not record identity. Noncommuting words are outside the contract and
must have an explicit counterexample to count-only substitution.

Budget: at most 300 CPU seconds total test execution, 512 MiB peak RSS, one
bounded contribution. Python reference only; no unsafe code, production writes,
workstation runs, corpus speed claim, catalogue import or adoption. Resource
observations are budget checks, not comparative benchmarks. Stop on a decisive
counterexample or exhausted budget; repairs retain all failed output and changed
rules in this log. Intended output: reusable exact reference, proof, raw checks,
full representation/cost accounting and one immutable product receipt.

## Pre-execution reasoning

For f(x)=a*x+b and g(y)=A*y+B, with a,A in {0,1}, composition has
map (A*a)*x+(A*b+B). Repetition counts add to
(c_f+c_g*a)*x+(d_f+c_g*b+d_g); step counts have the same rule.
Only nonconstant f images cross a g boundary; constant images select one band.
Thus raw output records equal Bf plus the number of these strict crossings.

For p(x)=x+1 mod n and anchor zero, saturated rows have constant destination
zero and exponent/steps n-x; unsaturated rows translate by k and have count k.
The singleton tail of the initial map is deliberately encoded by n-x so exact
coalescing survives squaring. This is certified algebraic input, not inferred
from measured output. General count-only labels need a common repeated word:
`ab` and `ba` have equal symbol counts and unequal ordered output.
