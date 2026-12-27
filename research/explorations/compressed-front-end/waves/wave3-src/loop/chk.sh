D=/home/user/mibz2/target/cfe-wave3/loop; C=/home/user/mibz2/corpora
f() { echo "$1 $(nice $D/bin/final check $1 9 $(awk '{print $3}' /home/user/mibz2/target/cfe/$2.blocks | sed -n "$3") 2>&1 | tail -2)"; }
f $C/wikidata.bz2 wikidata p
f /home/user/mibz2/target/cfe-join/in/h06.bz2 h06 p
f $C/other/rustc.bz2 rustc p
f $C/other/cargo.bz2 cargo p
f $C/other/text.bz2 text p
echo done
