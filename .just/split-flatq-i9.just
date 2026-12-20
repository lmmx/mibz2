# bench-split-flatq-i9: paired i9 A/B comparing `par-fused` (baseline) vs `par-fused,split-flatq`
# (co-designed SplitMtf + Branchless FlatQ-u16 + AVX2 FlatWire) on Wikidata x4 (10T unpinned + 1T)
# and guard corpora (text, runs, pattern), in both default and jcc32 builds; ~8 min (expect=20m).
#   just submit bench-split-flatq-i9
bench-split-flatq-i9:
    bash research/whole-span/i9/run.sh

validate-bench-split-flatq-i9:
    python3 research/whole-span/i9/validate.py
