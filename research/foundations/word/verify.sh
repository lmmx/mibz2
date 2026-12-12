#!/bin/sh
# Run in this directory. Pass trusted absolute paths for compressed copy and entropy file.
set -eu
wiki=$1
entropy=$2
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
check_digest() {
  actual=$(sha256sum "$1" | cut -d ' ' -f1)
  test "$actual" = "$2"
}
check_digest "$wiki" 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
check_digest "$entropy" 74b5a07b4c0d91cc37fca66c8c97b2d5f29019edee8c48ee1244291eeebaf5d3
compare_csv() {
  case "$1" in
    phase_contra|phase_peel) cmp "$d/$1.csv" "$1.csv" ;;
    *) check_digest "$d/$1.csv" "$(awk -v file="$1.csv" '$2==file {print $1}' full.sha256)" ;;
  esac
}
for batch in ${3:-a b c}
do
  case "$batch" in
    a) tests="test_action_word test_onefork phase_words phase_mass phase_countdown phase_contra phase_panel" ;;
    b) tests="phase_clock phase_groups phase_windows phase_certificate" ;;
    c) tests="test_islands phase_peel" ;;
    *) exit 1 ;;
  esac
  for t in $tests
  do
    echo "checking $t"
    if test "$t" != phase_certificate
    then
      g++ -std=c++20 -O3 -Wall "$t.cpp" -o "$d/$t"
    fi
    case "$t" in
      phase_certificate)
        python3 "$t.py" "$wiki" "$d/phase_groups.csv" "$d/phase_clock.csv" >"$d/$t.txt" ;;
      test_onefork|test_action_word)
        "$d/$t" >"$d/$t.txt" ;;
      phase_contra)
        "$d/$t" "$wiki" <"$entropy" >"$d/$t.csv" 2>"$d/phase_counts.txt"
        compare_csv "$t"
        cmp "$d/phase_counts.txt" phase_counts.txt
        continue ;;
      phase_mass|phase_peel)
        "$d/$t" "$wiki" <"$entropy" >"$d/$t.csv"
        compare_csv "$t"
        continue ;;
      phase_clock|phase_groups)
        "$d/$t" "$wiki" <"$entropy" >"$d/$t.csv" 2>"$d/$t.txt"
        compare_csv "$t"
        if test "$t" = phase_groups
        then
          "$d/$t" "$wiki" any <"$entropy" >"$d/phase_groups_any.csv" 2>"$d/phase_groups_any.txt"
          compare_csv phase_groups_any
          awk -F, 'NR==1 || $17!=""' "$d/$t.csv" >"$d/witness.csv"
          cmp "$d/witness.csv" witness.csv
          cmp "$d/phase_groups_any.txt" phase_groups_any.txt
        fi ;;
      *) "$d/$t" "$wiki" <"$entropy" >"$d/$t.txt" ;;
    esac
    cmp "$d/$t.txt" "$t.txt"
  done
  echo "verified $batch"
done
