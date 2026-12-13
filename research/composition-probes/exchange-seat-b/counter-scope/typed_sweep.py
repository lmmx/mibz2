"""Label the existing T124 cache accesses without changing their addresses or order."""
import csv
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
base = here.parents[3] / 'docs/journal/2026-12-08-routing-and-spelling'
leap = base / 'allsup_symmetry/leap'


def edit(source, old, new, occurrences=1):
    assert source.count(old) == occurrences, old
    return source.replace(old, new)


with tempfile.TemporaryDirectory() as tmp:
    tmp = Path(tmp)
    for helper in (leap/'joint/prepare.py', leap/'valleys.py'):
        subprocess.run([sys.executable, '-B', helper, tmp], check=True)
    scale = (tmp/'valley_scale.cpp').read_text()
    scale = edit(scale, 'struct Scale {', '''
enum Kind {Load, Store, Update};
struct Typed {
    int n[3]{};
    int note(Kind kind,bool missed) { n[kind]+=missed; return missed; }
    int sum() const { return n[0]+n[1]+n[2]; }
};
struct Scale {
    Typed typed;
    bool updating = false;''')
    scale = edit(scale, 'bool miss(int line) {', 'bool miss(int line,Kind kind=Load) {')
    scale = edit(scale, 'return c.miss(line);', 'return typed.note(kind,c.miss(line));')
    scale = edit(scale, 'int range(Region reg, int off, int len)',
                 'int range(Region reg, int off, int len,Kind access=Load)')
    scale = edit(scale, 'm+=miss(reg*65536+i);', 'm+=miss(reg*65536+i,access);')
    scale = edit(scale, 'bool mixed=miss(line)', 'bool mixed=miss(line,updating?Update:Load)')
    scale = edit(scale, 'if(!packets){edge(x);layout.toggle(x);}',
                 'if(!packets){updating=true;edge(x);layout.toggle(x);updating=false;}', 2)
    # Reading from the active slab on flush and reading MAP/FULL/TAIL on feed
    # already have the default Load. Here are the writes at the other sites.
    for expr in ('range(tail ? TAIL : FULL,base+p,std::min(n-p,64))',
                 'range(MAP,2*chunks,2)', 'range(MAP,2*t.chunks.back(),2)',
                 'range(ACTIVE,slab_id[i]*slab+t.pending,16)',
                 'range(ACTIVE,slab_id[i]*slab+t.pending,n)',
                 'range(ACTIVE,slab_id[i]*slab+t.pending,take)'):
        scale = edit(scale, expr, expr[:-1]+',Store)')
    (tmp/'valley_scale.cpp').write_text(scale)

    driver = (leap/'valleys.cpp').read_text()
    driver = edit(driver, 'FourWay wire;', '''FourWay wire; Typed wiring;
    auto access=[&](Kind kind,int line){return wiring.note(kind,wire.miss(line));};''')
    tuples = [
        ('wire.miss(top+i/8)', 'Store'), ('wire.miss(aux+next[a]++/32)', 'Store'),
        ('wire.miss(top+id++/8)', 'Load'), ('wire.miss(aux+k++/32)', 'Load'),
        ('wire.miss((x+j)/16)', 'Store'),
        ('for(int x=0;x<m;x+=64)input+=wire.miss(labels+x/64)', 'Store'),
        ('wire.miss(top+g.dict.by_bottom[j]/8)', 'Update'), ('wire.miss(index+j/16)', 'Store'),
        ('wire.miss(aux+z/64)', 'Store'),
        ('meet+=wire.miss(aux+z*carry/64);\n            auto bits', 'Load'),
        ('meet+=wire.miss(aux+z*carry/64);\n            if(carry', 'Store'),
        ('wire.miss(u.id*stride/64)', 'Store'), ('wire.miss(index+jj++/16)', 'Load'),
        ('wire.miss(top+b/8)', 'Load'), ('wire.miss(labels+x/64)', 'Load'),
        ('wire.miss(top+q/8)', 'Load'),
    ]
    for old, kind in tuples:
        driver = edit(driver, old, old.replace('wire.miss(', f'access({kind},'))
    assert driver.count('wire.miss(') == 1
    start = driver.index('    cout<<block')
    end = driver.index('\n}', start)
    driver = driver[:start] + '''    int total=reader+input+clear+bands+meet+seal;
    assert(wiring.sum()+run.typed.sum()==total);
    cout<<block<<','<<c.crc<<','<<(left?"21i":"00")<<','<<total;
    for (auto* group : {&wiring,&run.typed})
        for (int count : group->n) cout<<','<<count;
    cout<<'\\n';''' + driver[end:]
    driver = edit(driver, 'for(int arm:{0,11,12,21,33})replay(block,c,g,expected,arm/10,arm%10);',
                  'replay(block,c,g,expected,0,0);')
    (tmp/'typed.cpp').write_text(driver)
    cmd = [os.environ.get('CXX','g++'), '-std=c++17', '-O3']
    for path in (tmp, base/'allsup_symmetry/reread', leap, base/'open_walk_skip',
                 base/'bwt_surface_and_output_cuts/grammar'):
        cmd.extend(['-I',str(path)])
    subprocess.run([*cmd, tmp/'typed.cpp', '-o', tmp/'typed'], check=True)
    result = subprocess.check_output([tmp/'typed', *sys.argv[1:]], text=True)
    original = {(r['block'],r['arm']):(r['crc'],int(r['total']))
                for r in csv.DictReader((leap/'sweep.csv').read_text().splitlines())
                if r['arm'] in ('00','21i')}
    rows = list(csv.reader(io.StringIO(result)))[1:]
    totals = {arm:[0]*7 for arm in ('00','21i')}
    for block, crc, arm, *counts in rows:
        ints = [int(s) for s in counts]
        assert original.pop((block,arm)) == (crc,ints[0])
        totals[arm] = [x+y for x,y in zip(totals[arm],ints)]
    assert not original
    print('arm,total,wire_load,wire_store,wire_update,reader_load,reader_store,reader_update')
    for arm, v in totals.items():
        print(arm,*v,sep=',')
