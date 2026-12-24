"""Add a competing terminal sink to the original forest. Require the original receipt too."""

import csv, hashlib, os, subprocess, sys
from pathlib import Path
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
a = here.parents[1]
src = a / "leap/forest"
s = (src / "forest.cpp").read_text()


def add(needle, delta):
    global s
    assert s.count(needle) == 1, needle
    s = s.replace(needle, needle + delta)


add('#include "after.hpp"', '\n#include "both.hpp"')


def change(needle, replacement):
    global s
    assert s.count(needle) == 1, needle
    s = s.replace(needle, replacement)


s = s[: s.index("    vector<Piece> a;")] + '#include "units.inc"\n' + s[s.index("    int k=0;") :]
change("int i,int shift,bool terminal", "uint32_t i,int shift,bool terminal")
change("auto& v=a[i];", "auto v=piece(i);")
change("const auto& b=a[order[j]];", "auto b=piece(order[j]);")
change("for(int i=0;i<n;i++)if(!a[i].child)", "for(size_t i=0;i<a.size();i++)if(!a[i].child)")
change(
    "vector<int>().swap(order);", "vector<uint32_t>().swap(order);vector<uint64_t>().swap(units);"
)
# Leave the old logical-byte accounting columns in stdout for exact comparison.
change(
    "size_t treeBytes=a.size()*sizeof(Piece)+order.size()*sizeof(int);",
    """
    size_t treeBytes=size_t(n)*32;
    static_assert(sizeof(Piece)==28);
    assert(treeBytes-20*ones==a.size()*28+units.size()*8+order.size()*4);""",
)
add("After after(sep);", "\n    Ends lanes(m,bits,c.n>=65536);")
add(
    "after.make(bytes?ptr:store.data()+j.start,len,dest-first,root,width,mark,back);",
    "\n                lanes.send(dest-first,root,width,id,after);",
)
add("assert(after.start==mark);", "\n    auto dual=lanes.consume(after,c.crc);")
add(
    "auto final=after.consume(edges,bits,c.crc);",
    """
    assert(dual==final && dual.size()==size_t(lanes.total));
    if(c.n>=65536){
        lanes.control(after,edges);
        cerr<<block<<','<<c.crc<<','<<sep<<','<<m<<','<<lanes.pairs<<','<<lanes.split
            <<','<<lanes.total-lanes.split<<','<<ones<<','<<singles<<','<<buildBytes
            <<','<<buildBytes-20*singles<<','<<buildBytes-20*ones<<','<<lanes.one.size();
        lanes.single->print();lanes.both->print();cerr<<'\\n';
    }""",
)
with TemporaryDirectory() as t:
    tmp = Path(t)
    (tmp / "forest.cpp").write_text(s)
    (tmp / "check.cpp").write_bytes((src / "check.cpp").read_bytes())

    def run(name, params):
        cmd = [
            os.getenv("CXX", "g++"),
            "-std=c++17",
            "-O3",
            "-I",
            here,
            "-I",
            src,
            "-I",
            a.parent / "bwt_surface_and_output_cuts/grammar",
            tmp / (name + ".cpp"),
            "-o",
            tmp / name,
        ]
        subprocess.run(cmd, check=True)
        p = subprocess.run([tmp / name, *params], capture_output=True)
        if p.returncode:
            sys.stderr.write(p.stderr.decode()[-700:])
            p.check_returncode()
        return p

    small = run("check", [])
    assert small.stdout == (src / "check.txt").read_bytes() and not small.stderr
    print(small.stdout.decode().strip(), file=sys.stderr)
    files = []
    for row in (a / "leap/windows.sha256").read_text().splitlines():
        sha, n = row.split()
        p = Path(sys.argv[1]) / n
        assert hashlib.sha256(p.read_bytes()).hexdigest() == sha
        files.append(p)
    full = run("forest", files)
    assert full.stdout == (src / "forest.csv").read_bytes()
    print(
        "block,crc,marker,m,pairs,front,back,ones,leaves,build,leaf12,all12,singletons,"
        + ",".join(
            f"{arm}_{c}_{q}"
            for arm in ("old", "xor")
            for c in ("256", "2M")
            for q in ("store", "edge", "word", "output")
        )
    )
    sys.stdout.write(full.stderr.decode())
