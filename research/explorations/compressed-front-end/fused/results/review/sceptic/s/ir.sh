S=/home/user/mibz2/target/cfe-fused/review/sceptic
for f in "$@"; do for b in stock final; do n=$(nice valgrind --tool=none --log-file=/dev/null true; nice valgrind --tool=callgrind --callgrind-out-file=/dev/null $S/../../mem/jb/bin/$b once 1 $f 2>&1 | grep -o 'refs: *[0-9,]*' | tr -d 'refs: ,'); echo "$(basename $f) $b $n"; done; done
