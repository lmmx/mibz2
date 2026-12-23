#!/usr/bin/env bash
# Only the v5 executable runs between ab's child launch and its measurements.
set -euo pipefail
case ${2:-} in
  [dj]_base|[dj]_star|[dj]_route|--arms) ;;
  *) exit 2 ;;
esac
if [[ $# == 4 && $1 == child && $3 == 10 && $2 != --arms ]]; then
    read -r ticks < target/post-mtf-i9/clock-ticks
    exec "target/post-mtf-i9/$2" "$3" "$4" "$ticks"
fi
[[ $# == 3 && $1 == validate && $2 == --arms ]] || exit 2
exec python3 -B "${BASH_SOURCE[0]%/*}/build.py" "$3"
