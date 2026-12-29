"""Make a known-prefix relocation stressor without recompressing its blocks."""
import sys
from pathlib import Path
root=Path(sys.argv[1])
for suffix in ('.bz2','.raw'):
    with (root/('lead'+suffix)).open('wb') as out:
        for name in ['logs','compact','compact']:
            out.write((root/(name+suffix)).read_bytes())
