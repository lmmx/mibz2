# The i9 confirmation of the register-chain Narrow elimination (claim elimination-chain-production;
# docs/journal/2026-12-19-elimination-chain.md section 5, rule frozen in
# research/explorations/elimination-chain-production/i9/README.md): the commit this runs at
# against its merge base on master, whole decoder, default and jcc32 builds, Wikidata 1T (the
# decision cell), 6T and 10T, text 1T and 10T, perf stat at 1T; about 30 min.
#   just submit bench-elimination-chain-i9
bench-elimination-chain-i9:
    bash research/explorations/elimination-chain-production/i9/run.sh
