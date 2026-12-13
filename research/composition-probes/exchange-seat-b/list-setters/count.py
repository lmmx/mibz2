"""Count logical boundary and node writes in the independent scalar C++ cut loop."""
from pathlib import Path
import hashlib
import os
import subprocess
import sys
import tempfile

here=Path(__file__).resolve().parent
base=here.parents[3]/'docs/journal/2026-12-08-routing-and-spelling'
src=(base/'open_walk_skip/closed_open.cpp').read_text()
def replace(old,new):
    global src
    assert src.count(old)==1, old
    src=src.replace(old,new)
replace('static long long g_steps', 'static long long nodes=0,tails=0,heads=0,ties=0,common=0,pops=0;\nstatic long long g_steps')
replace('if (p >= 0) nd[p].next[s] = q;', 'if (p >= 0) {++nodes; nd[p].next[s] = q;} else ++heads;')
replace('if (q >= 0) nd[q].prev[s] = p; else tail[s] = p;',
        'if (q >= 0) {++nodes; nd[q].prev[s] = p;} else {++tails; tail[s] = p;}')
replace('unlink(loser, s);', '++pops; common+=(x==y); ties+=(nd[x].w==nd[y].w); unlink(loser, s);')
replace('nd[loser].prev[s] = winner;', 'nodes+=3; nd[loser].prev[s] = winner;')
replace('if (q >= 0) nd[q].prev[s] = loser; else tail[s] = loser;',
        'if (q >= 0) {++nodes; nd[q].prev[s] = loser;} else {++tails; tail[s] = loser;}')
replace('std::printf("LIMIT', 'std::printf("node_link_writes=%lld explicit_tail_writes=%lld missing_predecessor=%lld proper_or_common_ties=%lld coincident=%lld total_cuts=%lld\\n",nodes,tails,heads,ties,common,pops);\n    std::printf("LIMIT')
windows=[]
for line in (base/'allsup_symmetry/leap/windows.sha256').read_text().splitlines():
    sha,name=line.split()
    path=Path(sys.argv[1]).resolve()/name
    if hashlib.sha256(path.read_bytes()).hexdigest()!=sha: raise ValueError(name)
    windows.append(path)
with tempfile.TemporaryDirectory() as t:
    exe=Path(t)/'count'
    subprocess.run([os.getenv('CXX','g++'),'-std=c++17','-O2','-I',base/'bwt_surface_and_output_cuts/grammar',
                    '-x','c++','-','-o',exe],input=src.encode(),check=True)
    subprocess.run([exe,'16',*windows],check=True)
