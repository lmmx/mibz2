cd /home/user/mibz2/target/cfe-fused/review/answers
until [ -e log/camp2.done ]; do sleep 2; done
R=/home/user/mibz2
nice log/checked1 file $R/target/cfe-fused/mem/tiny/*.bz2 $R/target/verify-repair/made/*.bz2 $R/target/cfe-fused/mem/made/*.bz2 > log/g-made.txt 2>&1
nice log/release1 file $R/corpora/wikidata.bz2 $R/corpora/other/*.bz2 $R/target/cfe-join/in/h06.bz2 $R/target/cfe-fused/mem/jb/in/*.bz2 > log/g-real.txt 2>&1
echo done > log/camp4.done
