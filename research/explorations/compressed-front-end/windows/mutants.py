"""Does the checker see an error? Each mutant is the kernel with one change, built apart and run on made blocks and on two cargo blocks; the last
few, whose error is a load or a store out of place, on `seams`.

usage: python3 mutants.py [FIRST [LAST]]    from anywhere; builds in target/cfe-windows/mutant. Every line should say `caught`.
"""
import os
import pathlib
import shutil
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[3]
to = root / "target/cfe-windows/mutant"
MUTANTS = [
    ("one class of ranks up to 224 bytes", "if la <= 192 {", "if la <= 224 {"),
    ("rank 62 in the wrong class, first batch", "_mm256_cmpgt_epi8(_mm256_set1_epi8(-64), x)", "_mm256_cmpgt_epi8(_mm256_set1_epi8(-66), x)"),
    ("ranks 62 and 63 in the wrong class, woven", "static FIRST: Lanes = Lanes([0xC0C0_C0C0; 8]);", "static FIRST: Lanes = Lanes([0xBEBE_BEBE; 8]);"),
    ("a move inside an eight left out, first batch", "        step!(8 * i + 6, 7);\n", ""),
    ("a move inside an eight left out, woven", 'first_row!($n, $r, "6", "7"), ', '"", '),
    ("a move of an eight over another left out, woven", 'row1!("6"), row1!("7")', 'row1!("6"), ""'),
    ("a row with another's scale, woven", 'row2!("5", "ymm13"), row2!("6", concat!', 'row2!("5", "ymm12"), row2!("6", concat!'),
    ("pairs of eights in the wrong order", "for u in (0..i).rev() {\n            p[n]", "for u in 0..i {\n            p[n]"),
    ("rows over 127 not counted", "            self.over[usize::from(r[i] >> 8)] += rows - CAP;\n", ""),
    ("no ninth bit for a place of rank 62, first window", "_mm256_subs_epu8(_mm256_set1_epi8(64), _mm256_or_si256(r, z))", "_mm256_subs_epu8(_mm256_set1_epi8(62), _mm256_or_si256(r, z))"),
    ("no ninth bit for a place of rank 63, the others", "vpaddb ymm1, ymm4, ymmword ptr [{code} + ", "vpaddb ymm1, ymm5, ymmword ptr [{code} + "),
    ("marks not cleared in time", "self.stamp + LANES as u32 > 255", "self.stamp + LANES as u32 > 287"),
    ("the list's odd 32 not closed up", '"jz 6f",', '"jmp 6f",'),
    ("the pack begins too late, one class", '"and {moves:e}, 0xC0\\n"', '"and {moves:e}, 0xC0\\nadd {moves:e}, 32\\n"'),
    ("the pack begins too late, two classes", '"and {moves:e}, 0x1C0\\n"', '"and {moves:e}, 0x1C0\\nadd {moves:e}, 32\\n"'),
    ("the first new entries read after the pack", 'fresh!("0", "ymm5", "0")', 'fresh!("0", "ymmword ptr [{code}]", "0")'),
    ("a long run at a batch's first literal lost", "if i as usize >= BATCH {\n            (*to)", "if i as usize > BATCH {\n            (*to)"),
    ("no stop at a long run", '            "jb 7f",\n            concat!("cmp {i}', '            concat!("cmp {i}'),
    ("a run of seven symbols not long", "longs += usize::from(k > 6);", "longs += usize::from(k > 7);"),
    ("symbols after the block's end", "e[left..].fill(2);", "e[left..].fill(0);"),
    ("symbol 256 taken for 255", "(*b).s[self.place(b, p / 32) + k as usize] = 0;", "(*b).s[self.place(b, p / 32) + k as usize] = 255;"),
    ("symbol 256's places in any order", " || rest.first().is_some_and(|&q| q as usize <= src.at + p)", ""),
    ("a long run at the last literal", "if ((*(*turn).long).0 as usize) < end {", "if ((*(*turn).long).0 as usize) < end - W + 1 {"),
    ("symbols past the list not noticed", "_mm256_set1_epi8(la.min(255) as u8 as i8)", "_mm256_set1_epi8(-1)"),
    ("the first run left out of the list", "(*st).x[la - 1] += open << 8;", "(*st).x[la - 1] += (open - 1) << 8;"),
    ("a window's widths in the order of the literals", "s[k % 16 / 4][k / 16 * 16", "s[k % 16 / 4 ^ 1][k / 16 * 16"),
    ("the structure's first pass a step short", '            first!("96", "12"),\n', ""),
    # these for `seams`
    ("the pack's length without a sign", '"jl 5f",', '"jb 5f",', '"jge 4b",', '"jae 4b",'),
    ("symbols read past their end", "if left >= CHUNK + OVER {", "if left >= CHUNK + 64 {"),
    ("a chunk's masks past their array", "let turns = n.div_ceil(64) * 2;", "let turns = n.div_ceil(64) * 2 + 2;"),
    ("records past their buffer", "b.max_len / CAP as usize + 2 + 2 * W + 32", "b.max_len / CAP as usize"),
]
MEMORY = 4
first = int(sys.argv[1]) if len(sys.argv) > 1 else 0
last = int(sys.argv[2]) if len(sys.argv) > 2 else len(MUTANTS)
shutil.copytree(here, to, dirs_exist_ok=True)
toml = (here / "Cargo.toml").read_text().replace("../../../../target/cfe-windows/head", str(root / "target/cfe-windows/head"))
(to / "Cargo.toml").write_text(toml)
source = (here / "src/front.rs").read_text()


def build(name, *more):
    env = {**os.environ, "CARGO_TARGET_DIR": str(root / "target/cfe-windows" / name)}
    subprocess.run(["cargo", "build", "-j", "2", "--release", "-q", *more], cwd=to, env=env, check=True, stderr=subprocess.DEVNULL)
    return root / "target/cfe-windows" / name / "release"


def run(*command):
    try:
        return subprocess.run([str(x) for x in command], capture_output=True, text=True, timeout=60)
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(command, "time", "", "")


for i, (name, *changes) in list(enumerate(MUTANTS))[first:last]:
    changed = source
    for a, b in zip(changes[::2], changes[1::2]):
        assert changed.count(a) == 1, (name, changed.count(a))
        changed = changed.replace(a, b)
    (to / "src/front.rs").write_text(changed)
    if i < len(MUTANTS) - MEMORY:
        bin = build("build-mutant")
        runs = [("made", run(bin / "made", 1280, 5)), ("cargo", run(bin / "check", root / "corpora/other/cargo.bz2", root / "target/cfe/cargo.blocks", 30))]
    else:
        bin = build("build-mutant-guards", "--features", "guards")
        runs = [(f"seams {k}", run(bin / "seams", k)) for k in (4, 2)]
    said = next((l for _, r in runs for l in r.stderr.splitlines() if l.startswith(("case", "block")) or "stored" in l), "")[:90]
    caught = any(r.returncode for _, r in runs)
    print(f"{i:2} {name}: {'caught' if caught else 'NOT CAUGHT'} ({', '.join(f'{n} {r.returncode}' for n, r in runs)}) {said}", flush=True)
