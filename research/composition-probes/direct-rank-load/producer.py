"""Split III's pinned builder at final packing. Change only which successor is written."""

from pathlib import Path
import sys


def generate(src):
    original = (src / "room.hpp").read_text()
    line = (src / "rowline.hpp").read_text()
    body = original.split("void solve(const Bytes&l,u primary,Bytes&mask,Table&t){\n")[1]
    prepare, pack = body.split("    void check(const Table&t)const")[0].rsplit(
        "        t.data.assign", 1
    )
    pack = "        t.data.assign" + pack
    assert pack.endswith("    }\n") and pack.count("LineContent s;") == 1
    pack = pack[:-6].replace("LineContent s;", "Row<K> s;")
    rows = line.split("struct LineContent{\n")[1].split("    void read(")[1]
    rows = "    void read(" + rows.split("\n};")[0]
    assert rows.count("to[k]=p.id(p.next[i]);") == 1
    rows = rows.replace(
        "to[k]=p.id(p.next[i]);",
        "u vnext=i; for(u j=0;j<K;j++) vnext=p.next[vnext]; to[k]=p.id(vnext);",
    )
    print("template<u K> struct Row:LineContent {")
    print(rows)
    print("};")
    print("struct Builder:Make {")
    print("    [[gnu::noipa]] void setup(const Bytes& l,u primary,Bytes& mask) {")
    print(prepare, end="")
    print("    }")
    print("    template<u K> [[gnu::noipa]] Lanes<K> write(u primary,Table& t) {")
    print("        u n=p.n;")
    print(pack, end="")
    print("""
        Lanes<K> seed{};
        u x=primary;
        for (u i=0; i<K; ++i) {
            seed[i]=p.id(x);
            x=p.next[x];
        }
        return seed;
    }
};""")


if __name__ == "__main__":
    generate(Path(sys.argv[1]))
