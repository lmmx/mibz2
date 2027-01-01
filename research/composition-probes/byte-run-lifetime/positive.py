"""Additional address-space controls defined in LIMITS.md."""
from pathlib import Path
import os
os.environ['MALLOC_ARENA_MAX']='2'
s=Path(__file__).with_name('screen.py').read_text()
s=s[:s.index('def cells():')]+'''def cells():
    for w,cap in [(2,768),(4,768)]:
        for names in [['wiki'],['half','wiki','half']]:
            yield names,w,['base','S'],1,3,cap
    for w,cap in [(0,288),(4,768)]:
        yield ['wiki','text','r255','wiki'],w,['base','S','F'] if not w else ['base','S'],1,4,cap
'''+s[s.index('def run('):]
exec(compile(s,'screen.py','exec'))
