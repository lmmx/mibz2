#!/bin/bash
# mk NAME ROOT GLOB : at most 13.5 MB of matching files in a hash-shuffled order, one bzip2 -9 stream
cd ${WORK:?set WORK to the scratch directory}/${OUT:-h}
timeout 50 find $2 -type f -name "$3" -size +1k -size -3000k 2>/dev/null | head -60000 | python3 -c "
import sys,hashlib
for p in sorted(sys.stdin.read().split('\n')[:-1], key=lambda s:hashlib.md5(s.encode()).digest())[:6000]: print(p)" | tr '\n' '\0' | xargs -0 cat 2>/dev/null | head -c 13500000 | bzip2 -9 > $1.bz2
