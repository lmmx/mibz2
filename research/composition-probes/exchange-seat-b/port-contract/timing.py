"""Retest the one-lane control with padded sources and a complete pair on every repetition."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

here=Path(__file__).resolve().parent
repo=here.parents[3]
base=repo/'docs/journal/2026-12-08-routing-and-spelling'
wide=here.parent/'wired-rulers'
a=here.parents[1]/'exchange-seat-a/placement-check/wire_timed.cpp'


def once(source,old,new):
    assert source.count(old)==1,old
    return source.replace(old,new)


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--legacy-padded', action='store_true',
                    help='replay the old timing protocol with readable word tails')
parser.add_argument('windows', nargs='+')
args = parser.parse_args()

with tempfile.TemporaryDirectory() as work:
    root=Path(work)
    subprocess.run([sys.executable,base/'allsup_symmetry/reread/prepare.py',root],check=True)
    src=a.read_text()
    src=once(src,'struct Totals {','''static long long n_short=0,n_long=0,primary_size[3]{},n_unpadded=0;
static int maxword=0;
static double paired_walk=0,paired_place=0;
struct Totals {''')
    start=src.index('    vector<Word> words;')
    end=src.index('    // This table persists',start)
    src=src[:start]+'''    vector<vector<Byte>> padded;
    vector<Word> words;
    padded.reserve(g.dict.entries.size());
    for (auto& e:g.dict.entries) {
        U n=e.bytes.size();
        auto& w=padded.emplace_back(e.bytes);
        w.resize((n+15U)&~15U);
        words.push_back({w.data(),n});
    }
    for (auto s:stock) {
        int n=s.len;
        (n>16 ? n_long:n_short)+=s.count;
        if (n%16) n_unpadded+=s.count;
        maxword=std::max(maxword,n);
        if (U(g.mark)>=s.x && U(g.mark)<s.x+s.count) {
            int index=U(g.mark)==s.x ? 0 : U(g.mark)+1==s.x+s.count ? 2 : 1;
            ++primary_size[index];
        }
    }
'''+src[end:]
    start=src.index('        double tw=best_ns')
    end=src.index('    }\n    for (int x=0;x<g.m;++x) assert(positions',start)
    paired='''        std::array<double,5> walk{},placement{};
        // The setup already checked a complete placement. H is inactive at entry.
        for (int rep=0;rep<5;++rep) {
            auto run_walk=[&] {
                U got=0;
                walk[rep]=best_ns(1,[&] {
                    wire_plain(stock.data(),stock.size(),queue.data(),e2.data());
                    got=walk_one(e2.data(),words.data(),bits,g.mark,o2.data());
                });
                assert(got==g.text.size() && std::equal(g.text.begin(),g.text.end(),o2.begin()));
            };
            auto run_place=[&] {
                placement[rep]=best_ns(1,[&] {
                    forward(single.data(),single.size(),queue.data(),positions.data());
                    reverse_place(single.data(),single.size(),words.data(),bits,g.mark,g.text.size(),positions.data(),output.data());
                });
                assert(output==g.text);
            };
            if ((t.blocks+rep)%2==0) { run_place();run_walk(); }
            else { run_walk();run_place(); }
        }
        std::sort(walk.begin(),walk.end());std::sort(placement.begin(),placement.end());
        paired_walk+=walk[2]; paired_place+=placement[2];
'''
    if args.legacy_padded:
        src = src[:end] + '        paired_walk+=tw+tk; paired_place+=tr;\n' + src[end:]
    else:
        src = src[:start] + paired + src[end:]
    start=src.index('    std::cout<<"blocks,rows')
    end=src.index('    return t.blocks',start)
    src=src[:start]+'''    std::cout<<"blocks,visits,short_visits,long_visits,nonmultiple16_visits,max_word,primary_first_or_single,primary_interior,primary_last,walk_ms,place_ms,ratio\\n"
             <<t.blocks<<','<<t.m<<','<<n_short<<','<<n_long<<','<<n_unpadded<<','<<maxword
             <<','<<primary_size[0]<<','<<primary_size[1]<<','<<primary_size[2]<<','
             <<paired_walk/1e6<<','<<paired_place/1e6<<','<<paired_place/paired_walk<<'\\n';
'''+src[end:]
    cpp=root/'driver.cpp';exe=root/'driver'
    cpp.write_text(src)
    subprocess.run([os.getenv('CXX','g++'),'-std=c++17','-O3','-march=x86-64-v3','-I',root,'-I',wide,
                    '-I',base/'bwt_surface_and_output_cuts/grammar',cpp,'-o',exe],check=True)
    for rep in range(3):
        lines=subprocess.check_output([exe,*args.windows],text=True).strip().splitlines()
        if rep==0: print('run,'+lines[-2])
        print(f'{rep+1},'+lines[-1],flush=True)
