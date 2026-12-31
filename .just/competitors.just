# The other bzip2 decoders beside a released mibz2 on the i9, at every worker count from 1 to
# 20 (bench/competitors.py; the Competitor comparison page). A recipe per output contract and
# set of corpora, about an hour each, so that release work can go between them. RELEASE is a
# release tag. Each writes one tarball; `bench/competitors.py readback` records it.

bench-competitors-stream-wikidata RELEASE: (_bench-competitors "stream-wikidata" RELEASE)
bench-competitors-whole-wikidata RELEASE: (_bench-competitors "whole-wikidata" RELEASE)
bench-competitors-stream-text-records-random RELEASE: (_bench-competitors "stream-text-records-random" RELEASE)
bench-competitors-whole-text-records-random RELEASE: (_bench-competitors "whole-text-records-random" RELEASE)
bench-competitors-stream-pattern-onebyte-runs RELEASE: (_bench-competitors "stream-pattern-onebyte-runs" RELEASE)
bench-competitors-whole-pattern-onebyte-runs RELEASE: (_bench-competitors "whole-pattern-onebyte-runs" RELEASE)

_bench-competitors NAME RELEASE:
    git fetch -q origin '+refs/tags/v*:refs/tags/v*'
    python3 bench/competitors.py run {{NAME}} {{RELEASE}}

# The plan, and the tests of the record's checks. No timing.
validate-bench-competitors:
    python3 bench/competitors.py validate
    python3 bench/test_competitors.py
