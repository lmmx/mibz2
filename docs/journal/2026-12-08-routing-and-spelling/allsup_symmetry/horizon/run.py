"""Replay with the 10 Dec scalar driver. Use an untouched source, not a hand-translated oracle."""

from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib, subprocess, sys, os

here = Path(__file__).resolve().parent
base = here.parents[1]
source = Path(sys.argv[2]) if len(sys.argv) > 2 else base / "open_walk_skip/closed_open.cpp"
s = source.read_text()


def sub(a, b):
    global s
    assert s.count(a) == 1, a
    s = s.replace(a, b)


sub("static long long g_steps", '#include "suffix.hpp"\nstatic long long g_steps')
sub("++steps;", "++steps;scalar.push_back({a.w,b.w,a.id,b.id});")
sub("g_steps += steps;", "g_steps += steps; ft[0]=tail[0];ft[1]=tail[1];")
sub("static long long g_steps = 0;", "static long long g_steps = 0; static int ft[2];")
start = s.index("int main(")
body = s[s.index("            // nodes:") : s.index('    std::printf("LIMIT')]
for word in ["joins += r.size() - 257;", "nodes_total += nd.size();"]:
    assert word in body
    body = body.replace(word, "")
body = (
    body[: body.index("            int last =")]
    + """
    auto initial=nd;scalar.clear();
    int last=eliminate(nd,tail[0],tail[1],c.n,r);
    int m=retained;
    for(int cap:{8}){
        Info h=sweep(initial,tail,c.n,m,ns,c.runs.size(),nd,ft,r,cap,example);
        if(report)cout<<block<<','<<c.crc<<','<<LIMIT<<','<<c.n<<','<<c.runs.size()<<','<<ns<<','
            <<m<<','<<h.initial<<','<<h.introduced<<','<<h.steps<<','<<h.joins<<','<<h.ties
            <<','<<h.groups<<','<<h.once<<','<<h.eight<<','<<h.both<<','<<h.changes<<','<<h.many_ties
            <<','<<h.xties<<','<<h.blocked<<','<<h.part<<','<<h.reads<<','<<h.extras<<','<<h.writes
            <<','<<h.peak_bytes<<endl;
    }
"""
    + body[body.index("            if (LIMIT == 0) {") :]
)
body = body[: body.index("        }\n    }\n", body.index("mismatch in block"))]
body = body.replace("return 1;", "std::abort();")
s = (
    s[:start]
    + """
void test(const Column& c,int LIMIT,int block,bool report,bool example=false) {
    unsigned long long blocks=block+1;
    int retained=0;
"""
    + body
    + "\n}\n"
    + (here / "columns.inc").read_text()
)
with TemporaryDirectory() as t:
    exe = Path(t) / "test"
    subprocess.run(
        [
            os.getenv("CXX", "g++"),
            "-std=c++17",
            "-O3",
            "-I",
            here,
            "-I",
            base / "bwt_surface_and_output_cuts/grammar",
            "-x",
            "c++",
            "-",
            "-o",
            exe,
        ],
        input=s.encode(),
        check=True,
    )
    files = []
    if sys.argv[1] != "tiny":
        for row in (here.parent / "leap/windows.sha256").read_text().splitlines():
            sha, name = row.split()
            f = Path(sys.argv[1]) / name
            assert hashlib.sha256(f.read_bytes()).hexdigest() == sha
            files.append(f)
    subprocess.run([exe, *files], check=True)
