#!/bin/sh
# gen-text.sh OUT_DIR: text x4 as research/composition-probes/whole-output-prefault/gen-corpora.sh
# makes text (64 MiB of the repository's .rs and .md at 8bb59f60, bzip2 -9), four times over.
set -e
o=$1; mkdir -p "$o"
git archive 8bb59f60 | tar -x -C "$o" --wildcards '*.rs' '*.md' 2>/dev/null || true
(cd "$o" && git -C "$OLDPWD" ls-tree -r --name-only -z 8bb59f60 | tr '\0' '\n' | grep -E '\.(rs|md)$' | tr '\n' '\0' | xargs -0 cat) > "$o/text0"
python3 -c "import sys; d=open(sys.argv[1],'rb').read(); n=(64<<20)//len(d)+1; open(sys.argv[2],'wb').write((d*n)[:64<<20])" "$o/text0" "$o/text"
bzip2 -9 -k -f "$o/text"
cat "$o/text.bz2" "$o/text.bz2" "$o/text.bz2" "$o/text.bz2" > "$o/text-x4.bz2"
sha256sum "$o/text.bz2" "$o/text-x4.bz2"
