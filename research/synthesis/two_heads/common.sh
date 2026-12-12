# Run after setting w to the absolute path of the model archive.
f=$w/research/inverse-floor
d=$w/research/composition-probes/rank-issue-lead
v=$w/rot
datafile=$w/target/floor/reorder.bin
mkdir -p "$v"
(cd "$f"; grep reorder.bin reorder.log|sha256sum -c -)
python3 ../rotate/adapt.py "$d" "$v"
sed 's/"model.hpp"/"dispatch.hpp"/' "$d/writer.hpp" >"$v/emit.hpp"
flags=(-O3 -std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -I"$f" -I"$d" -I"$v")
