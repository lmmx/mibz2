#!/bin/bash
# Single full trusted pin. Optional arguments BASE CPU to rerun the timing tests.
set -eu
wiki=$1
entropy=$2
here=$PWD
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
check_digest() {
  test "$(sha256sum "$1" | cut -d ' ' -f1)" = "$2"
}
check_digest "$wiki" 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
check_digest "$entropy" 74b5a07b4c0d91cc37fca66c8c97b2d5f29019edee8c48ee1244291eeebaf5d3
python3 kraft.py >"$d/kraft.txt"
cmp kraft.txt "$d/kraft.txt"
for t in fragment_count fibres depthprice banks observations test_pieces test_ticket test_early
do
  echo "Checking $t"
  g++ -std=c++20 -Wall -O3 -march=skylake "$t.cpp" -o "$d/$t"
  case $t in
    test_*)
      "$d/$t" "$wiki" <"$entropy" >"$d/$t.txt"
      cmp "${t/early/ticket}.txt" "$d/$t.txt" ;;
    *) "$d/$t" "$wiki" <"$entropy" >"$d/$t.csv" ;;
  esac
done
(cd "$d" && sha256sum -c "$here/checks.sha256")
summarize(){
 python3 "$1.py" "$d/$2.csv" >"$d/$3.txt"
 cmp "$3.txt" "$d/$3.txt"
}
summarize fragment_stats fragment_count fragment_stats
summarize fibre_stats fibres fibre_stats
summarize depthprice depthprice depthprice
summarize bankstats banks banks
summarize obstats observations observations
python3 pairstats.py ticket1.txt early1.txt
python3 packet_stats.py pieces1.txt
if [ "$#" -ge 3 ]
then
 cpu=${4:-3}
 bash build.sh "$d/ticket" "$3" ticket
 taskset -c "$cpu" "$d/ticket/driver" "$wiki" NMPRNMRPMPNRPRMNRNPMPNRMNMPRMRNPRPMNMPNRPRMNRNPMNMRP >"$d/ticket.txt"
 cat "$d/ticket.txt"
 python3 pairstats.py "$d/ticket.txt"
 bash build.sh "$d/early" "$3" early
 taskset -c "$cpu" "$d/early/driver" "$wiki" PQRSPQSRQRPSRSQPSPRQRPSQPQRSQSPRSRQPQRPSRSQPSPRQPQSR >"$d/early.txt"
 cat "$d/early.txt"
 python3 pairstats.py "$d/early.txt"
 bash through.sh "$d/through" "$3"
 taskset -c "$cpu" "$d/through/driver" "$wiki" NFNFFNNFFNNFFNNFFNNFFNNFFN >"$d/f.txt"
 cat "$d/f.txt"
 python3 packet_stats.py "$d/f.txt"
fi
