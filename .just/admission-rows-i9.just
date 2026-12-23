# Open's second admission bound and counted pre-scan against master, fresh `decode_parallel` at 10
# threads on 1,200 distinct Wikidata blocks, Wikidata x4 and text, with an identical-build noise arm.
# Predictions and rule: research/composition-probes/unit-price-drift/i9/README.md. expect=20m.
#   just submit bench-admission-rows-i9
bench-admission-rows-i9:
    python3 research/composition-probes/unit-price-drift/i9/run.py
    bash bench/bundle.sh target/admission-rows-i9

validate-bench-admission-rows-i9:
    python3 research/composition-probes/unit-price-drift/i9/run.py validate
