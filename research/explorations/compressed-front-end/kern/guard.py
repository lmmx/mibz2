"""A copy of this crate for Valgrind's memcheck, which cannot see a read or write that leaves one array of `dense`'s `State` for the next.

usage: python3 guard.py [TO]    TO is target/cfe-kern-guarded by default

In the copy 64 bytes that may not be touched stand between every two fields of `State` (but `name` and `tail`, which the kernel reads as
one), and the buffer past its last whole chunk may not be touched either. Then

    cargo build --release                                                       in TO, with a target directory of its own
    valgrind --vex-guest-max-insns=20 --partial-loads-ok=no --error-exitcode=9 .../attack edges dense 150 1

(the shorter blocks because Valgrind stops at the long vector blocks of the shipped front and of this one otherwise). Outside Valgrind the requests do nothing.
"""
import pathlib
import re
import shutil
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[3]
to = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else root / "target/cfe-kern-guarded"
to.mkdir(parents=True, exist_ok=True)
shutil.copytree(here / "src", to / "src", dirs_exist_ok=True)
shutil.copy(here / "Cargo.lock", to)
(to / "Cargo.toml").write_text((here / "Cargo.toml").read_text().replace("../../../../target", str(root / "target")))

s = (here / "src/dense.rs").read_text()


def edit(a, b):
    global s
    assert s.count(a) == 1, (s.count(a), a)
    s = s.replace(a, b)


a = s.index("struct State {\n") + len("struct State {\n")
b = s.index("\n}\n", a) + 1
fields = s[a:b]
names = re.findall(r"^    (\w+): ", fields, flags=re.M)
guards = []


def after(m):
    if m[1] == "name":
        return m[0]
    guards.append(f"g_{m[1]}")
    return f"{m[0]}    g_{m[1]}: [u8; 64],\n"


fields = re.sub(r"^    (\w+): .*\n", after, fields, flags=re.M)
s = s[:a] + fields + s[b:]
# (a request is five instructions that change nothing; the first number is memcheck's code for it)
s += (
    '''
fn request(code: u64, p: *const u8, n: usize) {
    let args = [code, p as u64, n as u64, 0, 0, 0];
    // SAFETY: outside Valgrind nothing happens but that `rdx` stays 0
    unsafe {
        asm!("rol rdi, 3", "rol rdi, 13", "rol rdi, 61", "rol rdi, 51", "xchg rbx, rbx", inout("rax") args.as_ptr() => _, inout("rdx") 0u64 => _, in("rdi") 0u64)
    };
}
fn forbid(p: *const u8, n: usize) {
    request(0x4D43_0000, p, n)
}
fn allow(p: *const u8, n: usize) {
    request(0x4D43_0002, p, n)
}
fn guard(s: &State) {
    for g in ['''
    + ", ".join(f"&s.{g}" for g in guards)
    + '''] {
        forbid(g.as_ptr(), 64);
    }
}
'''
)
edit("        self.st.failed = self.way == Way::Plain;\n", "        guard(&self.st);\n        self.st.failed = self.way == Way::Plain;\n")
edit("        if self.out.len() < need {\n", "        allow(self.out.as_ptr(), self.out.len());\n        if self.out.len() < need {\n")
edit(
    "        let q = self.out.as_mut_ptr();\n",
    "        let q = self.out.as_mut_ptr();\n        let whole = in_out * 2 * STRIDE as usize;\n        forbid(q.add(whole), self.out.len() - whole);\n",
)
(to / "src/dense.rs").write_text(s)
print(to, len(guards), "guards")
