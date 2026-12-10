"""Count constructor paths in the unchanged weave policy, excluding its two readers."""
import csv
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
base = here.parent.parent
followup = base / 'pair_transport/followup'


def source():
    src = (followup / 'weave.cpp').read_bytes()
    assert hashlib.sha256(src).hexdigest() == 'a34f93c4b382c120c8bcf653ee7bd384fcf035f4bf4e56f82464b56eda157e68'
    s = src.decode()

    def edit(key, replacement):
        nonlocal s
        assert s.count(key) == 1, key
        s = s.replace(key, replacement)

    def before(key, extra):
        edit(key, extra + '\n        ' + key)

    before('struct Strip {', (here / 'hooks.inc').read_text())
    # A parent node visit includes the last, self-parent node. Follow the
    # actual path compression writes, separating union and final flatten.
    edit('int root(int i) {', '''int root(int i,int level=0) {
        auto& c = t.flatten ? t.final : t.join;
        if (!level) ++c.queries;
        ++c.nodes;
        c.deepest=max(c.deepest,level);''')
    edit('par[i]=root(j);', 'par[i]=root(j,level+1);')
    before('for(int i=0;i<(int)s.size();++i) {d.root(i);','t.flatten=true;')
    before('next[j].last=first[jump[a.v].last];','++t.extensions;')
    # Count comparator invocations. The comparator has identical order to
    # std::less<int>. Do not equate comparisons with distinct node reads.
    edit('map<int,Piece> from,to;', 'map<int,Piece,CountLess> from,to;')
    for key in ['if(x<N) check(from.emplace', 'if(y<N) check(to.emplace',
                'if(x<=N) check(from.erase', 'if(y<=N) check(to.erase']:
        before(key,key.split(' check(')[0]+' ++t.mutations;')
    before('auto [x,a,l]=to.at(z);','long start=t.cmp;')
    before('++m.steps;', 't.at_cmp+=t.cmp-start;')
    edit('auto i=lower_bound(entries.begin(),entries.end(),a.x);',
         'auto i=lower_bound(entries.begin(),entries.end(),a.x,[](int a,int b){++t.bisect;return a<b;});')
    before('return t.start<x;', '++::t.bisect;')
    before('rec.next=tail.to+(loc&1);','++t.routes;')
    before('if(i!=j && j<pair_rows && mate[i]<0 && mate[j]<0)', '''if(i!=j && j<pair_rows && mate[i]<0) ++t.greedy;''')
    before('for(int seed=-1;seed<k;++seed)', 'V distance(k);')
    before('colour[start]=1; stack.push_back(start);','++t.components;')
    edit('if(colour[y]<0) {colour[y]', '''if(colour[y]<0) {
                    distance[y]=distance[x]+int(y!=(x^1));
                    t.longest_mate=max(t.longest_mate,distance[y]);
                    t.tree_mates+=int(y!=(x^1));
                    colour[y]''')
    # Replay FIFO at alternate widths using the actual executed hop counts.
    before('auto selected=select_rows', '''for(int k:{4,8,16}) {
        V avail(k,0);
        for(auto j:jobs) *min_element(avail.begin(),avail.end())+=j.reads;
        t.cost[k]=*max_element(avail.begin(),avail.end());
    }
    check(t.cost[16]==m.rounds);''')
    before('j=edge[j].next;', '++t.wire;')
    before('Stats m;m.depth=d;', 't=Trace{};')
    before('if(!tiny) print_stats(name,m);', '''check(t.join.queries==2*m.active && t.final.queries==m.sites);
        check(t.wire==m.exit_rows);
        t.write(m.depth);''')
    return s


def run(columns):
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        f = root/'trace.cpp'
        f.write_text(source())
        subprocess.run(['g++', '-std=c++17', '-O3', f, '-o', root/'trace'], check=True)
        ref = list(csv.DictReader((followup/'blocks.csv').read_text().splitlines()))
        rows = []
        for item in csv.DictReader((base/'expected.csv').read_text().splitlines()):
            block = item['block']
            path = columns / ('block-'+block+'.L')
            assert hashlib.sha256(path.read_bytes()).hexdigest() == item['L_sha256']
            p = subprocess.run([root/'trace', path, item['primary']], check=True, capture_output=True, text=True)
            observed = list(csv.DictReader(p.stdout.splitlines()))
            extra = list(csv.DictReader(p.stderr.splitlines()))
            assert len(observed)==len(extra)==4
            for orig,counts in zip(observed,extra):
                orig['file'] = Path(orig['file']).name
                assert orig in ref and orig['depth']==counts['depth']
                ref.remove(orig)
                row = {'block':block, **counts}
                for k in ('refined_arcs','last_arcs','constraints','jump_sites','pair_steps','reports',
                          'jobs','probes','refill16','longest','records','visits'):
                    row[k]=orig[k]
                rows.append(row)
        assert not ref
        out=csv.DictWriter(sys.stdout,fieldnames=list(rows[0]),lineterminator='\n')
        out.writeheader()
        out.writerows(rows)


if __name__=='__main__':
    run(Path(sys.argv[1]))
