cd /home/user/mibz2/target/cfe-text; F=b-memory/files
for w in 2 4 10; do nice python3 w/each.py preader $w 31 $F/reader-two.bz2 $F/reader-four.bz2 $F/reader-two-b.bz2 $F/refused-reader.bz2; nice python3 w/each.py par $w 31 $F/refused-par.bz2; done
