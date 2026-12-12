#!/bin/sh
# Run from this directory. Supply the original run directory, extent.csv, wake.tsv.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
python3 -B occasions.py "$1" "$2" "$3" >"$tmp/services"
echo "9a11322cc69b96885345fe4263f5288f157993b1b5267fd66be4856c215c8c74  $tmp/services" | sha256sum -c -
for p in observe site
do
  g++ -std=c++20 -Wall -O3 "$p.cpp" -o "$tmp/$p"
  "$tmp/$p" "$tmp/$p.choices" <"$tmp/services" >"$tmp/$p.txt"
  cmp "$tmp/$p.txt" "$p.txt"
done
python3 -B test_site.py "$tmp/observe" "$tmp/site" >"$tmp/test_site.txt"
cmp "$tmp/test_site.txt" test_site.txt
python3 -B observe_check.py "$tmp/services" observe.txt "$tmp/observe.choices" >"$tmp/check"
cmp "$tmp/check" observe_check.txt
python3 -B site_check.py "$tmp/services" "$tmp/site.choices" site.txt >"$tmp/sitecheck"
cmp "$tmp/sitecheck" site_check.txt
echo "verified both models, every witness and the finite searches"
