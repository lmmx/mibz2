cd /home/user/mibz2/target/cfe-text; J=/home/user/mibz2/target; B=b-memory/files
nice python3 w/each3.py preader 4 31 b-memory/small/rustc-2500000-l9.bz2 $B/reader-four.bz2
nice python3 w/each3.py preader 10 31 $J/cfe-fused/mem/made/rows-taken-65600-both.bz2 b-memory/small/wiki-900000-l1.bz2 b/join/in/mixed-6.bz2 b/join/in/wiki-5.bz2 $B/reader-four.bz2
nice python3 w/each3.py par 2 31 $B/refused-par.bz2
nice python3 w/each3.py preader 2 31 $B/reader-two.bz2 $B/refused-reader.bz2
