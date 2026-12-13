"""Modify a private copy of III's checked driver. The implementation of Writer<5> stays exact."""

from pathlib import Path
import hashlib
import sys


def source(name, digest):
    path = root / name
    assert hashlib.sha256(path.read_bytes()).hexdigest() == digest
    return path.read_text()


def one(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


assert __debug__
root = Path(sys.argv[1])
source("own.hpp", "876f18690e66b0e94525cfa7b9718c360c481266e2e37087c6dbd951b75d5fdb")
source("owncheck.hpp", "07f021f1259a273c919bab5f235b0515ce20017eaf92d7e0e3ae3962d46f1ed0")
joined = source("joined.hpp", "d94d56e3d5578185d939d02144474e18cbd97ff84da0868c226eea17e2a477d8")
site = "                if constexpr(requires{late.address(origin,v.length);})"
hook = "                late.choose(v.width,origin);\n"
(root / "joined.hpp").write_text(one(joined, site, hook + site))
s = source("own.cpp", "538a774d3b2e8ad6aa9b8fd9d1e912b2d3ca50ec64c4d26187bc8cb75ac81627")
s = one(s, "struct Driver{", Path(__file__).with_name("decision.hpp").read_text() + "\nstruct Driver{")
s = one(s, "    static constexpr u count=7;", "    static constexpr u count=2; bool timed=false; std::ofstream dates;")
s = one(s, "Compiler<true,own::Writer<arm>>", "Compiler<true,Decision<arm>>")
s = one(s, "Trial<2>v2;Trial<3>v3;Trial<4>v4;Trial<5>v5;Trial<6>v6;", "")
s = one(s, "std::array<Record,8>", "std::array<Record,9>")
s = one(s, "std::array<wide,7>", "std::array<wide,count>")
s = one(s, "    levels::Meter meter;", "    levels::Meter meter, shifted;")
s = one(s, "            std::array<u,count> jobs;", """            if(!timed) {
                shifted=meter;
                reference(shifted,env.p,mode?nullptr:&dates);
            }
            std::array<u,count> jobs;""")
s = one(s, "for(u round=0;round<=(mode?1:7);round++){",
        "for(u round=timed;round<=(timed?(mode?1:8):0);round++){")
s = one(s, "for(u j=1;j<count;j++)std::swap(jobs[j],jobs[sample(j+1)]);",
        "jobs[0]=(i+round)&1; jobs[1]=1-jobs[0];")
s = one(s, "if(!round)audit(meter,b);", "if(!round)audit<5>(arm?shifted:meter,b);")
for j in range(2, 7):
    s = one(s, f"                        case {j}:run(v{j});break;\n", "")
s = one(s, "for(u j=0;j<=(mode?1:7);j++)", "for(u j=timed;j<=(timed?(mode?1:8):0);j++)")
s = one(s, "assert(argc==3);", "assert(argc==4);")
s = one(s, "    Driver v;", """    Driver v;
    v.timed=std::string(argv[3])=="measure";
    if(!v.timed){v.dates.open(argv[3],std::ios::binary);assert(v.dates);}""")
s = one(s, "    v.done();", "    v.done(); if(!v.timed)assert(v.dates.flush());")
(root / "charge.cpp").write_text(s)
