#!/bin/bash
# every file with many cases, a line each
cd /home/user/mibz2
ls corpora/wikidata.bz2 corpora/other/*.bz2 target/cfe-join/in/h06.bz2 target/cfe-text/b/join/in/*.bz2 target/cfe-fused/mem/{jb/in,made,tiny}/*.bz2 target/cfe-one/made/*.bz2 target/verify-repair/made/*.bz2
find target/cfe-fused/review/memory target/cfe-text/a-answers target/cfe-text/a-memory -name '*.bz2'
