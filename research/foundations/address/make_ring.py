"""Apply only to a fresh experiment tree. Keep all reference modes in the same build."""

from pathlib import Path
from hashlib import sha256
import sys
import shutil

here = Path(__file__).resolve().parent
ref = Path(sys.argv[1]).resolve()
out = Path(sys.argv[2]).resolve()
assert out != ref and ref not in out.parents and out not in ref.parents
assert (
    sha256((ref / "src/placed.rs").read_bytes()).hexdigest()
    == "31696fdd46c019970937ff106be3b5dc7217b2310507cafc9a40281490403b18"
)
assert (
    sha256((ref / "src/lib.rs").read_bytes()).hexdigest()
    == "7082d1152b951281290ce95a48deb08d2b500454abc689d371417a0050ad4c83"
)
if not out.exists():
    out.mkdir()
    (out / ".ring-study").write_text("private\n")
assert (out / ".ring-study").is_file()
shutil.copytree(ref / "src", out / "src", dirs_exist_ok=True)
for f in ("LICENSE-APACHE", "LICENSE-MIT", "README.md"):
    shutil.copyfile(ref / f, out / f)
manifest = (ref / "Cargo.toml").read_text()
(out / "Cargo.toml").write_text(
    manifest[: manifest.index("[dev-dependencies]")]
    + manifest[manifest.index("[profile.release]") : manifest.index("[[example]]")]
)
lib = out / "src/lib.rs"
lib.write_text(
    lib.read_text()
    + '\n#[cfg(feature="pooled-division")]\n#[doc(hidden)]\npub mod advance;\n'
)

v = (ref / "src/placed.rs").read_text()
v = (
    "//! Experimental analogue of placed.rs with a speculative byte layout.\n"
    + v[v.index("#![forbid") : v.index("/// \x60data\x60 decoded by the placed pool:")]
)
v += r"""
pub fn decode_with(data:&[u8],threads:usize,workers:usize,ring:usize,pairing:bool,extra:&[u64],mut sink:impl FnMut(&[u8]))->Result<PlacedStats,Error>{
    let defer=0;
"""
w = (ref / "src/placed.rs").read_text()
v += w[
    w.index("    let workers = workers.max(1);") : w.index(
        "/// \x60decode_placed_with\x60, its bytes"
    )
]


def replace(lhs, rhs):
    global v
    assert v.count(lhs) == 1, lhs
    v = v.replace(lhs, rhs)


replace(
    "    pub fallback: bool,",
    """    pub fallback: bool,
    pub layout_ns: u64, pub previews: usize, pub preview_len: usize,""",
)
replace("struct State {", (here / "ownership.rs").read_text() + "\nstruct State {")
replace("    cands: &'a [u64],", "    cands: &'a [u64],\n    slots: &'a [Slot],")
replace(
    "            if !st.resolve(i, Len::Bytes(len)) {",
    """            let Some(off)=self.slots[i].destination(i,len,&st.lens) else { return; };
            st.offs[i]=off;
            if !st.resolve(i, Len::Bytes(len)) {""",
)
replace(
    "            let room = |st: &State, off: usize| st.consumed + self.ring.capacity() >= off + p.len;\n            let fits = p.len <= self.ring.capacity();",
    """            let stride=self.slots[p.i].stride(p.len);
            let room=|st:&State,off:usize|st.consumed.saturating_add(self.ring.capacity())>=off+stride;
            let fits=stride<=self.ring.capacity();""",
)
replace(
    "    fn lend(&self, off: usize, len: usize,",
    "    fn lend(&self, off: usize, len: usize, stride:usize,",
)
replace("        st.consumed = off + len;", "        st.consumed = off + stride;")
replace(
    "    let mut delivered = 0usize;\n    loop {",
    "    let mut nominal = 0usize;\n    let mut seq=0usize;\n    loop {",
)
replace(
    "                    let Some(p) = pool.take(i) else {",
    """                    if i!=seq {return Err(Fallback);}
                    seq+=1;
                    let Some(p) = pool.take(i) else {""",
)
replace("p.off != delivered", "p.off != nominal")
replace(
    "                    pool.lend(p.off, p.len, &mut sink);\n                    delivered += p.len;",
    """                    let stride=pool.slots[i].stride(p.len);
                    pool.lend(p.off,p.len,stride,&mut sink);
                    nominal+=stride;""",
)
replace(
    "    let n = cands.len();",
    "    let n = cands.len();\n    let (slots,layout_ns,previews,preview_len)=layout(data,&cands,&levels,pairing);",
)
replace("        cands: &cands,", "        cands:&cands,slots:&slots,")
# st.base and st.consumed still track the real consumer. lens tracks publication
# and guards the worker entering the common range second.
replace(
    "            frontier: 0,",
    "            frontier: n, // physical address needs no prefix of other published lengths",
)
replace(
    "    let mut stats = pool.lock().stats;",
    "    let mut stats = pool.lock().stats;\n    stats.layout_ns=layout_ns;stats.previews=previews;stats.preview_len=preview_len;",
)
# Remove original comments that no longer describe the experiment.
for s in [
    "/// Move the frontier over every resolved candidate",
    "/// Resolve candidate \x60i\x60's length, unless the chain already has",
]:
    replace(s, "// No cumulative offset advance in this experiment.")
(out / "src/advance.rs").write_text(v)
(out / "src/bin").mkdir(exist_ok=True)
shutil.copyfile(here / "run_ring.rs", out / "src/bin/run_ring.rs")
shutil.copyfile(here / "ring_guards.rs", out / "src/bin/ring_guards.rs")

# The same harness, 0 and P crossed with the two room limits in one process.
# Four periods with a balanced first-order carryover design.
driver = (here / "run_ring.rs").read_text()
driver = (
    driver[: driver.index("    let ring: usize = args")]
    + """
    let reps:usize=args.next().unwrap().parse().unwrap();
    let arms=[(b'0',1048576usize),(b'P',1048576usize),(b'0',8388608usize),(b'P',8388608usize)];
"""
    + driver[driver.index("    let data = bytes.repeat") :]
)
driver = driver.replace("for &c in &arms {", "for &(c,ring) in &arms {")
driver = (
    driver[: driver.index("            let c = arms[")]
    + """
            let (c,ring)=arms[(j+[0,1,3,2][h])%4];
"""
    + driver[
        driver.index(
            "            let mut z = Observe::default();",
            driver.index("            let c = arms["),
        ) :
    ]
)
(out / "src/bin/cross_ring.rs").write_text(driver)
