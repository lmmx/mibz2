#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -Werror unambtest.cpp -o ../../target/unambtest
../../target/unambtest >unambtest.txt
