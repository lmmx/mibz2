#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -Wall -Wextra -Werror -pedantic position_test.cpp -o "$d/position-test"
"$d/position-test" >position_test.log
