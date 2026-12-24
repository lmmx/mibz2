#!/bin/sh
# quiet.sh CPU BINARY FILE: wait until eight calls of the base arm lie within 10% of each other
for i in 1 2 3 4 5 6 7 8 9 10; do
  taskset -c "$1" "$2" "$3" 1 9 one | awk '{lo=$2; hi=$2; for (j=2; j<=9; j++) {if ($j<lo) lo=$j; if ($j>hi) hi=$j}
    printf "gate: spread %.3f\n", hi/lo; exit hi/lo > 1.10}' && exit 0
  sleep 1
done
echo "gate: never quiet"
