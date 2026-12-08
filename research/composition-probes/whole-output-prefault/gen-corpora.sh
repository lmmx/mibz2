#!/bin/sh
# gen-corpora.sh OUT_DIR: the two guard corpora (run from the repository root at 8bb59f60)
set -e
o=$1; mkdir -p "$o"
python3 -c "import random,sys; random.seed(20261208); open(sys.argv[1],'wb').write(random.randbytes(32<<20))" "$o/random"
git ls-files -z '*.rs' '*.md' | xargs -0 cat > "$o/text0"
python3 -c "import sys; d=open(sys.argv[1],'rb').read(); n=(64<<20)//len(d)+1; open(sys.argv[2],'wb').write((d*n)[:64<<20])" "$o/text0" "$o/text"
bzip2 -9 -k -f "$o/random" "$o/text"
sha256sum "$o/random.bz2" "$o/text.bz2"
