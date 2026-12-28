#!/bin/bash
# in instrumented disposable tree after test build
set -eu
export CASES=$(python3 -c 'import json; print(";".join(k+"="+v for k,v in reversed(json.load(open("../files.json")).items())))')
cargo test --locked --lib demand_census -- --nocapture --test-threads=1
