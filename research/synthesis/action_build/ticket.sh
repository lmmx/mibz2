#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/action_build"
w=${1:?new scratch}
src=${2:?path to clock directory}
mkdir -p "$w"
cd "$w"
sed -e 's@Transfer \*data,Cut \*cuts){@Transfer *data,Cut *cuts,const B *limit,size_t room){@' \
    -e '/U x;memcpy(\&x,b,8);/i\                if(limit-b<16||p>=room||m>=900200)return {0,0,0,0};' \
    "$d/run.hpp" > bounded.hpp
grep -q 'limit-b' bounded.hpp
sed -e 's@d=$base/research/synthesis/letter_queue@d=$base/research/synthesis/letter_queue\nnew=$base/research/synthesis/action_build@' \
    -e 's@-I. -I"$src" -c "$d/ticket.cpp"@-I. -I"$new" -c "$new/ticket.cpp"@' \
    "$d/../letter_queue/build.sh" > ticket_build.sh
cd "$d"
bash "$w/ticket_build.sh" "$w" "$src" "${3:-letter}"
