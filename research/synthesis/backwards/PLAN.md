# The direction of observation

The worker decodes a left-to-right instruction stream. For every short
run it knows its letter and the number of previous short occurrences of
the letter. It does not yet have the final histogram. Can those names
serve as the route itself? At threshold 16 a yes would remove 14M pushes
to different queues, keep the whole-word induction and expose one
chronological stream to fusion with the front. A new direction must beat
[the tour](../replication/README.md), which already uses the induction
and gets its order by parallel forward reads.

Let S denote the short positions in L, including the compulsory position
p even inside a long run. T is LF(S) in F order. Q:T→S is the unshuffle
by L letter, a restriction of Ψ = LF⁻¹. H:S→T follows Ψ through zero
or more other edges. For each t in T we have one word of forward steps
from H⁻¹(t) to Q(t), including the last edge. All its nonfinal letters
come from the wide induction. It depends on neither the value Q(t)
nor any traversal from p.

During MTF, Q⁻¹(s) has coordinates (letter, local ordinal).
The usual materialization of QH in S order routes these records by
letter. Instead after the histogram, B(t) = Q⁻¹(H⁻¹(t)) is an interval
copy from the chronological tape with a change of coordinates and a
uniform word ID. Tour B from Q⁻¹(p). This gives all the old words
in reverse sequence, with unchanged spellings. A reverse iterator in
the writer suffices. Periodic and other inputs outside the certified
single cycle can fall back immediately.

First measure the actual substitution from shipped Run records.
Require exact x1 and x4 delivery including checks and folds, audit
admission, compare resource counts and use controlled whole-decoder
tests on the local Xeon. Also test periodic and arbitrary columns.
The pitch is a *route to fusion*. If paying the local-to-global
conversion everywhere is onerous, consider alternative coordinates
or a change of object, including *parts* of S and T. Do not interpret
a writer speedup on a supplied relation as an end-to-end gain.
