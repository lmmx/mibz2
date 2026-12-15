"""The unchanged paired estimate with the grouped arm's predeclared dispatch."""
from pathlib import Path
import subprocess as sp
from stage import inherited
import sys

if __name__=="__main__":
    src=inherited("score.py").decode()
    check='assert (int(width)==0)==(a=="shipped")'
    assert src.count(check)==1
    src=src.replace(check,'''fallback = a=="shipped" or (a in ("frame","slice") and key!="wikidata")
            want = 0 if fallback else (3 if a=="budget" and key=="random" else 4)
            assert int(width)==want,(key,a,width,want)''')
    here=Path(sys.argv[1]).resolve()
    if not (here/"bench.py").exists():
        (here/"bench.py").write_bytes(inherited("bench.py"))
    (here/"score-v.py").write_text(src)
    for base in sys.argv[2:]:
        sp.run([sys.executable, "-B",here/"score-v.py",here/"run",base], check=True)
