"""Compile isolated paid clocks and an independent per-row correctness build."""

from pathlib import Path
import subprocess as sp
import sys

from oracle import driver, once, stock

HERE = Path(__file__).resolve().parent
BUILD = """                let built=self.forward.build::<false>(r.records(),_counts,n,orig_ptr);"""
FILL = """                assert!(crate::runs::fill(r,n,&mut self.tt,k));"""
WALK = """                walk_back_room_with_kernels(&mut self.tt,orig_ptr,out,&mut self.seg,k);"""


def overlay(dest, kind, mode):
    """Replace one eligible Runs site and leave fallback and CRC processing in place."""
    if kind == "base":
        stock(dest, kind, mode)
        return
    assert kind in ("relay", "strip") and mode in ("check", "clock", "")
    stock(dest, "base", "clock")
    bwt = dest / "src/bwt.rs"
    s = bwt.read_text()
    folder = bwt.parent / "bwt"
    folder.mkdir(exist_ok=True)
    code = (HERE / "forward.rs").read_text()
    if kind == "strip":
        code = sp.check_output(
            ["patch", "--fuzz=0", "-s", "-o", "-", HERE / "forward.rs", HERE / "strip.patch"],
            text=True,
        )
    (folder / "forward.rs").write_text(code)
    s += "\nmod forward;\n"
    s = once(s, "pub struct Segmented {", "pub struct Segmented {\n    forward: forward::Forward,")
    if mode == "clock":
        s = once(s, FILL, BUILD + "\n                if !built {\n" + FILL + "\n                }")
        s = once(
            s,
            WALK,
            """                if built {
                    if !self.forward.walk(out,&mut self.seg) {
                        assert!(crate::runs::fill(r,n,&mut self.tt,k));
                        walk_back_room_with_kernels(&mut self.tt,orig_ptr,out,&mut self.seg,k);
                    }
                } else {
                    walk_back_room_with_kernels(&mut self.tt,orig_ptr,out,&mut self.seg,k);
                }""",
        )
        s = once(
            s,
            "4*self.tt.0.capacity(),0,out.capacity()",
            "4*self.tt.0.capacity(),self.forward.bytes(),out.capacity()",
        )
    else:
        s = s[: s.index("const UNREAD:u64 = u64::MAX;")] + "\nmod forward;\n"
        s = once(s, "        let t0 = (thread_cpu_ns(), std::time::Instant::now());\n", "")
        end = s.index("                return true;", s.index(FILL))
        check = """
                assert!(crate::runs::fill(r,n,&mut self.tt,k));
                let mut expected=Vec::new();
                walk_back(&self.tt,orig_ptr,&mut expected);
                if built {
                    self.forward.verify(&self.tt.0,orig_ptr);
                    assert!(self.forward.walk(out,&mut self.seg));
                    self.forward.verify(&self.tt.0,orig_ptr);
                } else {
                    walk_back_room_with_kernels(&mut self.tt,orig_ptr,out,&mut self.seg,k);
                }
                assert!(*out==expected && out.len()==n);
                eprintln!("{} {n} {} {orig_ptr}",if built {"OK"} else {"REF"},r.records().len());
"""
        normal = """
                if built && self.forward.walk(out,&mut self.seg) { return true; }
"""
        if mode == "check":
            s = s[: s.index(FILL)] + BUILD + check + s[end:]
        else:
            s = s[: s.index(FILL)] + BUILD + normal + s[end + len("                return true;") :]
    bwt.write_text(s)


if __name__ == "__main__":
    driver.edit = overlay
    driver.build(Path(sys.argv[1]).resolve(), sys.argv[2])
