"""Check a single active descriptor per pair against the scalar induction transcript."""
from pathlib import Path
import csv
import io
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
base = here.parents[3] / 'docs/journal/2026-12-08-routing-and-spelling'
horizon = base / 'allsup_symmetry/horizon'
src = (horizon / 'suffix.hpp').read_text()

def edit(needle, replacement):
    global src
    assert src.count(needle)==1, needle
    src = src.replace(needle,replacement)

# Keep a test-only presence bitmap. A stale lower descriptor is forbidden even
# if a previous pair at that coordinate left bytes that happen to be useful.
edit('vector<Bits> mask;', 'vector<Bits> mask; vector<unsigned char> valid;')
edit('mask((size+64)/64+2)', 'mask((size+64)/64+2),valid(size+1)')
edit('void put(int e,End a)', 'void put(int e,End a,bool keep)')
edit('item[e]=a.pack();','valid[e]=keep; if(keep)item[e]=a.pack();')
edit('e>=1 && has(e)', 'e>=1 && has(e) && valid[e]')
edit('int once=0,', 'int init_stores=0, hot_stores=0, final_pairs=0; int once=0,')
edit('auto pair_at=[&]', 'bool init=true; auto pair_at=[&]')
edit('sides[0].put(a,{b,w,id});sides[1].put(b,{a,w,id});', '''
        bool settled=max(a,b)<=m;
        bool keep0=settled || a>=b, keep1=settled || b>=a;
        sides[0].put(a,{b,w,id},keep0);
        sides[1].put(b,{a,w,id},keep1);
        (init?h.init_stores:h.hot_stores)+=int(keep0)+int(keep1);
        h.final_pairs+=!init && settled;
''')
# The full head plane now belongs only to the U/J audit. Acquisition consults
# the sparse high-end plane. Verify that omitting a lower write never needs to
# erase an old high bit at an address that the moving frontier can still reach.
edit('vector<Bits> mask;', 'vector<Bits> mask,high_heads;')
edit('mask((size+64)/64+2),valid', 'mask((size+64)/64+2),high_heads(mask.size()),valid')
edit('valid[e]=keep; if(keep)item[e]=a.pack();', """
        assert(keep || !valid[e]);
        if(keep) {
            valid[e]=1;
            item[e]=a.pack();
            high_heads[1+e/64]|=Bits(1)<<(e%64);
        }""")
edit('Bits v=mask[j]', 'Bits v=high_heads[j]')
edit('v|=mask[j-1]', 'v|=high_heads[j-1]')
edit('// U counts','init=false;\n    // U counts')
edit('int take=0,reads=0;', 'int take=0,reads=0,peer_max=0;')
edit('if(e<=m)break;', 'if(e<=m || e<=peer_max)break;')
edit('mask^=high;++take;', 'peer_max=max({peer_max,p.v[0].peer,p.v[1].peer});\n            mask^=high;++take;')

with tempfile.TemporaryDirectory() as t:
    root=Path(t)
    h=root/'allsup_symmetry/horizon'
    h.mkdir(parents=True)
    for name in ['bwt_surface_and_output_cuts','open_walk_skip','allsup_symmetry/leap']:
        (root/name).symlink_to(base/name, target_is_directory=True)
    (h/'columns.inc').write_text((horizon/'columns.inc').read_text().replace(
        'writes,bytes\\n', 'writes,bytes,init_stores,hot_stores,final_pairs\\n'))
    (h/'suffix.hpp').write_text(src)
    run=(horizon/'run.py').read_text().replace(
        '<<h.peak_bytes<<endl;', "<<h.peak_bytes<<','<<h.init_stores<<','<<h.hot_stores<<','<<h.final_pairs<<endl;")
    (h/'run.py').write_text(run)
    tiny=subprocess.run([sys.executable,h/'run.py','tiny'], capture_output=True)
    if tiny.returncode or tiny.stderr!=(horizon/'tiny.txt').read_bytes():
        raise RuntimeError(tiny.stderr.decode()[-1000:])
    full=subprocess.run([sys.executable,h/'run.py',Path(sys.argv[1]).resolve()], capture_output=True)
    if full.returncode:
        raise RuntimeError(full.stderr.decode()[-1000:])
    rows=list(csv.DictReader(io.StringIO(full.stdout.decode())))
    with (horizon/'blocks.csv').open() as f:
        original=list(csv.DictReader(f))
    assert len(rows)==len(original)==1165
    # The earlier stop in gathering can change the rejected lookahead only.
    for old,new in zip(original,rows):
        for k in old:
            if k not in ('reads','wasted','conflicts'):
                assert new[k]==old[k],(k,new,old)
    print('limit,blocks,steps,groups,descriptor_reads,old_hot_stores,new_hot_stores,init_stores,settled_emits')
    for limit in ('0','8','16','24','32'):
        selected=[r for r in rows if r['limit']==limit]
        fields=('steps','snapshots','reads','writes','hot_stores','init_stores','final_pairs')
        print(limit,len(selected),*(sum(int(r[k]) for r in selected) for k in fields),sep=',')
