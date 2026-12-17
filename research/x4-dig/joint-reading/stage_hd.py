"""Huffman-read decomposition (research only): thread-CPU around the block header (bit-map,
selectors, code lengths, table builds: `read_block_header`) inside the compact read, and a count
of slow-path entries (`decode_entry_slow`: sub-LUT codes > 10 bits, EOB, symbol 256).
Slots: 3 "hdr" (CPU), 4 "slow" (count only).

Usage: python3 -B stage_hd.py ORACLE_TREE DEST
"""
import shutil, sys
from pathlib import Path


def main():
    src, dest = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest)
    lib = dest / "src/lib.rs"
    t = lib.read_text()
    for old, new in [
        ('pub const NAMES: [&str; 3] = ["candidates", "huff", "front"];',
         'pub const NAMES: [&str; 5] = ["candidates", "huff", "front", "hdr", "slow"];'),
        ("pub static CPU: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];",
         "pub static CPU: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];"),
        ("pub static COUNT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];",
         "pub static COUNT: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];\n"
         "    #[inline(always)]\n    pub fn bump(i: usize) { COUNT[i].fetch_add(1, Relaxed); }"),
    ]:
        assert t.count(old) == 1, old
        t = t.replace(old, new)
    lib.write_text(t)
    b = dest / "src/block.rs"
    t = b.read_text()
    i = t.index("pub(crate) fn read_item_compact_with_scratch(")
    old = "        match read_block_header(br, level, scratch) {"
    j = t.index(old, i)
    t = t[:j] + "        match { let _sp = crate::jr::start(3); let h = read_block_header(br, level, scratch); _sp.stop(); h } {" + t[j + len(old):]
    b.write_text(t)
    h = dest / "src/huff.rs"
    t = h.read_text()
    old = "    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (Result<u16, ErrorKind>, Reg) {\n"
    assert t.count(old) == 1
    h.write_text(t.replace(old, old + "        crate::jr::bump(4);\n"))
    print(f"staged at {dest}")


if __name__ == "__main__":
    main()
