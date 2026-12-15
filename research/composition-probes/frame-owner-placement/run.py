"""Use the paired #3486 fresh-process measurement with exact planned refusals."""
from pathlib import Path
from stage import inherited
import subprocess as sp
import sys

d=Path(sys.argv[1]).resolve()
tools=d/"bench.py"
s=inherited("bench.py").decode()
s=s.replace('(a=="shipped")','(a=="shipped" or (a in ("frame", "slice") and path.name!="wikidata"))')
s=s.replace('(arm=="shipped")','(arm=="shipped" or (arm in ("frame", "slice") and path.name!="wikidata"))')
assert s.count('path.name!="wikidata"')==2
tools.write_text(s)
arms=sys.argv[5:] or ["shipped","vector","budget","frame"]
sp.run([sys.executable, "-B",tools,d/"build/drive",sys.argv[2],d/"run","4",*sys.argv[3:5],*arms],check=True)
