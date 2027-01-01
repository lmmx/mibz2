"""R is selected by S on a separate release build with R.patch applied over reuse.patch."""
from pathlib import Path
import os,sys
limit=sys.argv[3]=='limit'
if limit and os.environ.get('MALLOC_ARENA_MAX'):
    assert os.environ['MALLOC_ARENA_MAX']=='2'
# Generate only the specified process plan, using the original frozen runner.
src=Path(__file__).with_name('screen.py').read_text()
plan="""def cells():
    if args.suite=='limit':
        if os.environ.get('MALLOC_ARENA_MAX')=='2':
            yield ['wiki','text','r255','wiki'],0,['base','R'],1,4,288
        else:
            yield ['wiki'],0,['base','R'],1,3,272
            yield ['half','wiki','half'],0,['base','R'],1,3,272
        return
    yield ['wiki'],0,['base','reader','S','R'],8,4,0
    for name in corpora:
        yield [name],0,['base','S','R'],3,3,0
"""
s=src[:src.index('def cells():')]+plan+src[src.index('def run('):]
s=s.replace('    data=[work/', '''    if mode=='R':
        exe=work/('R'+layout+'.bin')
        mode='S'
    data=[work/''')
exec(compile(s,'screen.py','exec'))
