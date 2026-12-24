#!/usr/bin/env python3
"""Re-use the checked C++ control, with one plain walk compiled for all widths.

All substitutions are in a temporary directory. Input order is w00..w11.
Count the independent contraction kernel with --gap. Use --unroll for the
GCC sensitivity check on the plain emission loop.
"""

import subprocess as sp
import sys
import tempfile
from pathlib import Path

import count

here = Path(__file__).resolve().parent
root = here.parent


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


def lanes(tmp, unroll=False):
    # One executable so each tail width gets exactly the same batch loop.
    h = (here / "kernel.hpp").read_text()
    h = edit(h, "active[4]", "active[16]")
    h = edit(h, "plain_ir(BlockIR*)", "plain_ir(BlockIR*, U)")
    (tmp / "kernel.hpp").write_text(h)
    k = (here / "kernel.cpp").read_text()
    k = edit(k, "U w[4]", "U w[16]")
    # Initialise the plain slot at each start, avoiding a library memset.
    k = edit(k, "Slot lanes[4]{};", "Slot lanes[16];")
    k = edit(k, "s.a=next++;", "s.run[0]=s.run[1]={}; s.a=next++;")
    k = edit(k, "void walk(BlockIR& b)", "void walk(BlockIR& b, U width=4)")
    k = edit(k, "while (k<4)", "while (k<width)")
    k = edit(
        k,
        "plain_ir(BlockIR* b) { walk<Plain>(*b)",
        "plain_ir(BlockIR* b, U width) { walk<Plain>(*b,width)",
    )
    cases = "".join(
        f"case {i}: batch<mode,{i}>(b,lanes,round,done); break;\n" for i in range(5, 17)
    )
    k = edit(k, "case 4:", cases + "case 4:")
    if unroll:
        loop = "        for (U i=0;i<k;++i) step<mode>"
        k = edit(k, loop, "        #pragma GCC unroll 16\n" + loop)
    # Do not instantiate the two skip policies.
    k = k[: k.index('extern "C" void decisions_ir')]
    d = (here / "driver.cpp").read_text()
    d = d[: d.index("        Base b(g.m);")] + d[d.index("    }\n\n    void run(") :]
    d = edit(d, "void run(std::string arm,", "void run(U width,")
    d = edit(d, 'bool priced=arm=="book" || arm=="live";', 'const std::string arm="plain";')
    d = (
        d[: d.index("        if (priced) prepare_ir")]
        + """
        plain_ir(&b,width);
        auto walk=ir_count;
        ir_count=0;
        assemble_ir(&b);
        auto assembly=ir_count;
        assert(edge==original);
"""
        + d[d.index("        // Independent exact") :]
    )
    d = (
        d[: d.index("        std::cout<<block")]
        + """
        std::cout<<block<<','<<col.crc<<','<<width<<','<<g.m<<','<<walk<<','<<assembly<<'\\n';
"""
        + d[d.index("    }\n};\n\nint main") :]
    )
    d = (
        d[: d.index('    std::cout<<"block,crc')]
        + """
    std::cout<<"block,crc,k,m,walk,assembly\\n";
"""
        + d[d.index("    int blocks=0;") :]
    )
    d = edit(
        d,
        'for (auto arm:{"plain","book","live","tape"}) data.run(arm,',
        "for (U width=1;width<=16;width*=2) data.run(width,",
    )
    return k, d


def run(tmp, inputs, gap, unroll):
    if gap:
        kernel = (root / "gap_contract.cpp").read_text()
        driver = (root / "gap_catalogue.cpp").read_text()
    else:
        kernel, driver = lanes(tmp, unroll)
    (tmp / "kernel.cpp").write_text(kernel)
    (tmp / "driver.cpp").write_text(driver)
    inc = ["-I", count.inc, "-I", here, "-I", root]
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
    cut = -1 if gap else -2
    assert [r.split(b",")[:cut] for r in a.splitlines()] == [
        r.split(b",")[:cut] for r in b.splitlines()
    ]
    print("First window matched per instruction and per block", file=sys.stderr)
    sp.run([block, *inputs], check=True)


if __name__ == "__main__":
    gap = sys.argv[1:2] == ["--gap"]
    unroll = sys.argv[1:2] == ["--unroll"]
    inputs = sys.argv[1 + gap + unroll :]
    if not inputs:
        raise SystemExit(
            "usage: python3 scale.py [--gap|--unroll] windows/wikidata-20261019/w*.bin"
        )
    with tempfile.TemporaryDirectory() as folder:
        run(Path(folder), inputs, gap, unroll)
