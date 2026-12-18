"""Compose a checked successor with the current compact worker and #3429 copiers."""

import runpy
import shutil
from pathlib import Path

here = Path(__file__).resolve().parent
prior = here.parent / "whole-pool-parallel-copy"
helper = runpy.run_path(str(prior / "stage.py"))


def patch(src, arm, swap):
    pool = src / "pooled.rs"
    file = src / "pooled/parallel_copy.rs"
    file.parent.mkdir(exist_ok=True)
    shutil.copyfile(prior / file.name, file)
    swap(pool, helper["NEW"], helper["FACTOR"])
    swap(
        src / "stream.rs",
        "const MAX_ITEM: usize =",
        "pub(crate) const MAX_ITEM: usize =",
    )
    swap(
        pool,
        "Bits::at(self.data.as_ref(), bit);",
        "parallel_copy::item_bits(self.data.as_ref(), bit);",
    )
    pool.write_text(
        pool.read_text()
        + "\npub mod parallel_copy;\n"
        + (here / "packet.rs").read_text()
    )
    swap(
        file,
        "if threads < 10 || !dense(data) {",
        "if threads != 0 { return Some(threads); }\n    if threads < 10 || !dense(data) {",
    )
    swap(pool, "let levels: Vec<u32> = cands", "let mut levels: Vec<u32> = cands")
    swap(
        pool,
        "        let n = cands.len();\n        Pool {",
        "        mark_pairs(bytes, &cands, &mut levels);\n        let n = cands.len();\n        Pool {",
    )
    swap(
        pool,
        "    crc: u32,\n    worker: usize,",
        "    crc: u32,\n    count: u32,\n    worker: usize,",
    )
    swap(
        pool,
        "            let mut out = {\n                let mut st",
        """            if self.levels[i] == 0 {continue;}
            let paired = self.levels.get(i + 1) == Some(&0);
            let mut out = {
                let mut st""",
    )
    swap(
        pool,
        "                    v.reserve(n.saturating_sub(v.len()));",
        """                    if paired {
                        v.reserve_exact((n+4096).saturating_sub(v.len()));
                    } else {
                        v.reserve(n.saturating_sub(v.len()));
                    }""",
    )
    s = pool.read_text()
    a = s.index("                bytes.ok().map(|bytes| Done")
    b = s.index("            }));", a)
    pool.write_text(s[:a] + (here / "finish_packet.rs").read_text() + s[b:])
    swap(
        pool,
        "    fn take(&self, i: usize) -> Option<Done> {",
        """    fn take(&self, i: usize) -> Option<Done> {
        if self.levels[i] == 0 {return None;}""",
    )
    swap(
        pool,
        "combined.rotate_left(1) ^ done.crc",
        "combined.rotate_left(done.count) ^ done.crc",
    )
    if arm == "packetgrid":
        lib = src / "lib.rs"
        s = lib.read_text()
        a = s.index("pub(crate) fn decode_parallel_shaped(")
        b = s.index("\n}", a) + 2
        original = s[a:b]
        matched = (
            original.replace(
                "pub(crate) fn decode_parallel_shaped(", "fn matched_shaped("
            )
            .replace("StreamDecoder::new(", "StreamDecoder::workers(")
            .replace("        Kernels::detect(),", "        Kernels::detect(), true,")
        )
        lib.write_text(
            s
            + "\n"
            + matched
            + """
pub fn matched(data: &[u8], threads: usize, inline: bool) -> Result<Vec<u8>, Error> {
    let mut shape = whole::Shape::for_input(data.len());
    if inline {shape.copiers = 0;}
    matched_shaped(data,threads,shape)
}
"""
        )
        swap(
            file,
            "pub fn decode(data: &[u8], threads: usize)",
            """pub fn inline(data: &[u8], threads: usize) -> Result<(Vec<u8>, bool), Error> {
    let mut shape = whole::Shape::for_input(data.len());
    shape.copiers = 0;
    if let Some(bytes) = candidates(data,threads).and_then(|c| assemble(data,threads,c,shape)) {
        return Ok((bytes,true));
    }
    crate::decode_parallel(data,threads).map(|v| (v,false))
}

pub fn decode(data: &[u8], threads: usize)""",
        )
