"""Add this directory's arms to #3723's harness: wire.py HUFF_SCREEN_DIR

HUFF_SCREEN_DIR is a copy of research/explorations/hot-loop-chain-huffman/huff-screen from
branch research/hot-loop-chain-huffman-harness at 2c2f5bb8cd. Every edit must match once.
"""
import pathlib
import shutil
import sys

here = pathlib.Path(__file__).parent
src = pathlib.Path(sys.argv[1]) / "src"


def edit(name, *pairs):
    path = src / name
    text = path.read_text()
    for old, new in pairs:
        assert text.count(old) == 1, (name, old)
        text = text.replace(old, new)
    path.write_text(text)


shutil.copy(here / "regroup.rs", src)
for arm in ("bridge.rs", "oracle.rs"):
    shutil.copy(here / arm, src / "variants")
edit("variants/mod.rs", ("pub mod v9;\n", "pub mod v9;\npub mod bridge;\npub mod oracle;\n"))
FIELDS = "lut sub_lut limit base perm sym_len min_len multi alpha eob".split()
COPY = ", ".join(f"{f}: self.{f}" for f in FIELDS)
edit(
    "a/huff.rs",
    (
        "impl Default for Huff {",
        "impl Huff {\n    pub(crate) fn copy(&self) -> Huff {\n        Huff { "
        + COPY
        + " }\n    }\n}\n\nimpl Default for Huff {",
    ),
)
edit(
    "main.rs",
    ("mod variants;", "mod regroup;\nmod variants;"),
    (
        "fn main() {",
        'fn main() {\n    if std::env::var_os("SBP").is_some() {\n        return regroup::main();\n    }',
    ),
    ("    ok: bool,\n}", "    ok: bool,\n    ends: Vec<Reg>,\n    nb: Vec<std::cell::Cell<u32>>,\n}"),
    ("            ok,\n", "            ok,\n            ends: Vec::new(),\n            nb: Vec::new(),\n"),
    ('    "V6" => v6::kernel,', '    "V6" => v6::kernel,\n    "B" => bridge::kernel,'),
    (
        "fn run_arm(arm: &str",
        """/// `decode_runs_inner`'s loop with each run's end state given (variants/oracle.rs)
#[target_feature(enable = "bmi2")]
#[inline(never)]
unsafe fn oracle_run<const MODE: u8>(
    b: &Block,
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut SymBuf,
) -> (Result<(), ErrorKind>, Reg) {
    let mut r = b.r0;
    let mut ck = 0usize;
    patches.clear();
    for ((&(g, n), end), nb) in b.runs.iter().zip(&b.ends).zip(&b.nb) {
        let mut k = nb.get();
        let (t, target) = (&b.tables[g as usize], n as usize * GROUP);
        assert!(r.pos + n as usize * 125 + 16 <= b.data.len());
        match variants::oracle::kernel::<_, MODE>(
            t, &mut r, &b.data, chunk, patches, &mut ck, syms, target, end, &mut k,
        ) {
            Ok(true) => return (Ok(()), r),
            Ok(false) => {
                if MODE == 3 {
                    nb.set(k);
                }
            }
            Err(err) => return (Err(err), r),
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

fn run_arm(arm: &str""",
    ),
    (
        '    if arm == "V9" {',
        """    match arm {
        "OR" => return unsafe { oracle_run::<0>(b, chunk, patches, syms) },
        "OD" => return unsafe { oracle_run::<1>(b, chunk, patches, syms) },
        "OC" => return unsafe { oracle_run::<2>(b, chunk, patches, syms) },
        "OL" => return unsafe { oracle_run::<4>(b, chunk, patches, syms) },
        "count" => return unsafe { oracle_run::<3>(b, chunk, patches, syms) },
        _ => {}
    }
    if arm == "V9" {""",
    ),
)
