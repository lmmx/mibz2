# R2 lex-phrase-starts: global (non-tour, non-walk) identification of lex-parse phrase starts

State: CHECKPOINT 1 (2026-12-24 ~16:40Z): laws L1-L8 proved and exhaustively checked (ALL PASSED, 83,564 (T,p)
pairs + 126 periodic classes); 12-block census done (L3 exact on 818,480 heads; S(p) = p-free attractor up to 2 rows).
Pricing and verdict in progress. Build-free. Owner: R2 lex-phrase-starts inventor.
Scripts and raw outputs: `rounds/R2/lex-phrase-starts/` only.

## Question
R1 visit-lower-bound leaves one copy window open: a phrase-start-rank constructor that is neither a tour of
a locally chosen retained set nor a walk, at <= 9.6 ns per phrase-start rank (pf; <= 13.8 direct; 6.0M
ranks; <= 3.8 ns per maximal run). Changed premise examined here: characterise lex-parse phrase starts
GLOBALLY in rank/run space (fixed points of a run-level map built from per-run quantities: widths, LF
bases, irreducible-LCP order relations, Phi-stretch lengths) so they are computable without text
positions; then their ranks and copy schedule. Or prove that any such characterisation needs text
positions (SA samples) at Omega(v) run heads (= the r-index toehold, #119), closing the window.

## Plan
1. Fix exact definitions (lex parse, cyclic; PLCP; Phi-stretches; irreducible LCPs) and verify on exhaustive
   small texts in Python.
2. Derive the rank-space characterisation of lex phrase starts: start i is a phrase start iff
   PLCP[i] != PLCP[i-1] - 1 (or i-1 literal/end) ... relate to "row isa[i] is a run head" plus PLCP order.
3. Identify what quantities a run-space map must know (irreducible LCP values at run heads; which
   head reaches which via Phi), and whether they can be computed from runs alone.
4. Information/model argument: what an L-run-space computation without SA samples can decide.
5. Counts on captured blocks (fit 47,120,194,85,5,41; held 359,367,305,321,399,387).
6. Price; verdict.

## Mechanism (exact)
(draft) Lex phrase starts = the orbit of the stretch-constant reach map rho'(x) = psi^max(1,lcp[x])(x) from p;
rho is constant on Phi-stretches (one value per run head), so the parse is the orbit of a run-head map Psi(h)
= stretch head of rho(h). Every PLCP = 0 position (rows C[c]) is a phrase start (synchronisation), so the
cyclic chain through the lcp-0 rows is a p-free set A and S(p) = transient(p) + A on [i1, n). Irreducible
decomposition: lcp[k] = d(k) - 1 + [k1 not first of byte](1 + min lcp(pc(k1), k1]), k1 = Phi-successor head.

## Exactness
(pending)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
