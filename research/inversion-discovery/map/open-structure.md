# Map part "open": Open structure, coordinates and Lean laws

Status: SKELETON (in progress). Owner of this file: foundation-map worker "open".

Question: a compact, exact, source-pinned description of the shipped Open route as a mathematical
object, so later inventors need not read the sources.

Plan:
1. Retained set R, record cuts at 255, arena, right-end elimination (4 cases), bands, links, tour,
   inline/long words, tape/dictionary, origPtr/mark, RLE1/CRC. (sources: docs/site/stages/*.md, dsl.py, src/open.rs)
2. Coordinate in which pi_R is a piecewise translation; piece count in plain R-rank order
   (tiny numpy check on 1-2 captured blocks; reproduce m and bands of block-costs.tsv).
3. Lean inventory (research/lean-bwt/LeanBwt/*.lean): name, file:line, one-line statement.
4. block-costs.tsv column meanings.

Scripts/outputs: map/open-structure/
