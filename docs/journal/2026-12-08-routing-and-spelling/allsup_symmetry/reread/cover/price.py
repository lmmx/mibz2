"""Compare the same four-lane walk with ordinary and coset-packed edges."""

from pathlib import Path
import sys
import tempfile

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[2] / "open_walk_skip/instruction"))
import scale
import count
import subprocess as sp
from scale import edit


def generate(tmp):
    kernel, driver = scale.lanes(tmp, False)
    driver = edit(driver, "for (U width=1;width<=16;width*=2)", "for (U width=4;width<=4;++width)")
    header = tmp / "kernel.hpp"
    header.write_text(
        edit(header.read_text(), "    U* e;", "    U* e; std::uint16_t* half; U* exceptions;")
        + '\nextern "C" U pack(BlockIR*);\nextern "C" void covered(BlockIR*);\n'
    )
    # Add a second walk instantiation so both see the same layout and flags.
    kernel = edit(kernel, "enum Mode { Plain,", "enum Mode { Cover, Plain,")
    kernel = edit(kernel, "if constexpr (mode!=Plain)", "if constexpr (mode!=Plain && mode!=Cover)")
    for x in ("s.x", "lanes[i].x"):
        assert kernel.count("b.e[" + x + "]") == 2
        kernel = kernel.replace("b.e[" + x + "]", "(mode==Cover?fetch(b," + x + "):b.e[" + x + "])")
    for suffix in ("|=tag", "&=~tag"):
        kernel = edit(
            kernel,
            "b.e[x]" + suffix + ";",
            "(mode==Cover?b.exceptions[b.half[x]&32767]:b.e[x])" + suffix + ";",
        )
    kernel = edit(kernel, "namespace {", (here / "pack.inc").read_text() + "\nnamespace {")
    kernel += '\nextern "C" void covered(BlockIR* b){walk<Cover>(*b,4);}\n'
    driver = edit(
        driver,
        "plain_ir(&b,width);",
        """plain_ir(&b,width);
        auto ordinary=ir_count;
        std::vector<std::uint16_t> cells(8*((b.m+6)/7));
        vector<U> extra(32768);
        assert(edge==original && b.dispatch==b.m);
        b.used=0;
        b.half=cells.data();b.exceptions=extra.data();
        ir_count=0;
        U used=pack(&b);
        auto build=ir_count;
        assert(used<=32768 && b.bits<31 && dict.size()<=(tag>>b.bits));
        std::fill(full.begin(),full.end(),0x5a);
        for(auto& s:b.seg) {s.length=s.end=0;std::fill_n(s.tail,S,0xc3);}
        ir_count=0;
        covered(&b);""",
    )
    driver = edit(driver, "a=g.bar[s.end];", "a=g.bar[s.end-(s.end>>3)];")
    driver = edit(
        driver,
        "assert(edge==original);",
        """assert(edge==original);
        for(U j=0;j<b.m;++j) {
            U y=j+j/7, f=g.f[j], v=cells[y];
            U restored=v>=32768 ? extra.at(v&32767) : (U(cells[y|7])<<15)|v;
            assert(restored==((U(g.dict.code[j])<<b.bits)|(f+f/7)));
        }""",
    )
    driver = edit(
        driver, "<<g.m<<','<<walk", "<<g.m<<','<<used<<','<<ordinary<<','<<build<<','<<walk"
    )
    driver = edit(driver, "k,m,walk,assembly", "k,m,used,ordinary,pack,walk,assembly")
    return kernel, driver


def run(tmp, inputs):
    kernel, driver = generate(tmp)
    (tmp / "kernel.cpp").write_text(kernel)
    (tmp / "driver.cpp").write_text(driver)
    inc = ["-I", count.inc, "-I", scale.here, "-I", scale.root]
    sp.run(
        ["g++", *count.flags, *inc, "-S", tmp / "kernel.cpp", "-o", tmp / "kernel.s"], check=True
    )
    sp.run(
        [
            "g++",
            "-O3",
            "-std=c++17",
            "-Wall",
            "-Wextra",
            "-Werror",
            *inc,
            "-c",
            tmp / "driver.cpp",
            "-o",
            tmp / "driver.o",
        ],
        check=True,
    )
    source = (tmp / "kernel.s").read_text()
    plain = count.build(tmp, "plain", source, instrument=False)
    block = count.build(tmp, "block", source)
    single = count.build(tmp, "single", source, single=True)
    a, b, c = (sp.check_output([exe, inputs[0]]) for exe in (plain, block, single))
    assert b == c
    cut = -4
    assert [r.split(b",")[:cut] for r in a.splitlines()] == [
        r.split(b",")[:cut] for r in b.splitlines()
    ]
    print("First window matched per instruction and per block", file=sys.stderr)
    sp.run([block, *inputs], check=True)


if __name__ == "__main__":
    assert len(sys.argv) > 1
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(tmp), sys.argv[1:])
