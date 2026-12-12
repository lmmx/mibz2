"""Use the archive control's differential test, also comparing bytes delivered before errors."""
from pathlib import Path
import sys
src=(Path(__file__).resolve().parent.parent/'diagonal'/'robust.py').read_text()
assert src.count('value=(3,r.stdout)')==1
src=src.replace('value=(3,r.stdout)','value=(3,r.stdout,hashlib.sha256(dest.read_bytes()).hexdigest())')
exec(compile(src,'robust.py','exec'))
