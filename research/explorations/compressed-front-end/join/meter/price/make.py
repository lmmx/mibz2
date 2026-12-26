"""The pricing program: a copy of ../../sim with this directory's main.rs and pipe.rs, and with the lines that move
between the second level and what lies beyond it counted. Prices are the simulator's own: `check-price.sh` runs both.

usage: make.py DIRECTORY
"""
import pathlib
import shutil
import sys

here = pathlib.Path(__file__).resolve().parent
sim, out = here.parents[2] / "sim", pathlib.Path(sys.argv[1])
if out.exists():
    shutil.rmtree(out)
shutil.copytree(sim, out, ignore=shutil.ignore_patterns("target"))
shutil.rmtree(out / "src/bin")
(out / "src/bin").mkdir()
shutil.copy(here / "src/main.rs", out / "src/bin/price.rs")
shutil.copy(here / "src/pipe.rs", out / "src/pipe.rs")


def edit(file, pairs):
    p = out / file
    s = p.read_text()
    for old, new, n in pairs:
        assert s.count(old) == n, f"{file}: {s.count(old)} of {old!r}"
        s = s.replace(old, new)
    p.write_text(s)


edit("src/lib.rs", [("pub mod trace;", "pub mod trace;\npub mod pipe;", 1)])
edit("src/trace.rs", [
    ("struct Mapped {", "pub(crate) struct Mapped {", 1),
    ("    maps: Vec<(u64, u64, u64, String)>,\n    files", "    pub(crate) maps: Vec<(u64, u64, u64, String)>,\n    pub(crate) files", 1),
    ("    fn bytes(&mut self, at: u64", "    pub(crate) fn bytes(&mut self, at: u64", 1),
    ("    static RAW:", "    pub(crate) static RAW:", 1),
])
edit("src/model.rs", [
    # a line's dirty mark goes with it from the first level to the second, and out of the second
    ("    used: Vec<u64>,\n    tick: u64,\n}", "    used: Vec<u64>,\n    dirty: Vec<bool>,\n    tick: u64,\n}", 1),
    ("used: vec![0; sets * ways], tick: 0 }", "used: vec![0; sets * ways], dirty: vec![false; sets * ways], tick: 0 }", 1),
    ("    fn put(&mut self, line: u64, ready: u64) {", """    /// Count only: the line in this level that is written to, if it is here
    fn soil(&mut self, line: u64) -> bool {
        let s = (line as usize % self.sets) * self.ways;
        let w = (s..s + self.ways).find(|&w| self.tag[w] == line);
        w.map(|w| self.dirty[w] = true).is_some()
    }
    /// The line that leaves, if it was written to
    fn put(&mut self, line: u64, ready: u64) -> Option<u64> {""", 1),
    ("        (self.tag[w], self.ready[w], self.used[w]) = (line, ready, self.tick);\n",
     """        let gone = (self.dirty[w] && self.tag[w] != line).then_some(self.tag[w]);
        self.dirty[w] = false;
        (self.tag[w], self.ready[w], self.used[w]) = (line, ready, self.tick);
        gone
""", 1),
    ("    misst: u64,\n}\n\nfn physical", """    misst: u64,
    /// lines brought into the second level, and written lines that left it
    lines_in: u64,
    lines_out: u64,
}

fn physical""", 1),
    ("            misst: 0,\n        }\n    }\n", """            misst: 0,
            lines_in: 0,
            lines_out: 0,
        }
    }
    fn put1(&mut self, line: u64, ready: u64) {
        if let Some(x) = self.l1.put(line, ready) {
            // (a second level that has dropped the line would take it back; the prices do not)
            self.lines_out += !self.l2.soil(physical(x)) as u64;
        }
    }
    fn put2(&mut self, line: u64, ready: u64) {
        self.lines_in += 1;
        self.lines_out += self.l2.put(line, ready).is_some() as u64;
    }
""", 1),
    ("                self.l1.put(line, r);", "                self.put1(line, r);", 1),
    ("            self.l1.put(line + 1, r);", "            self.put1(line + 1, r);", 1),
    ("                self.l2.put(p, r);", "                self.put2(p, r);", 1),
    ("                    self.l2.put(p, at + c.l3 - c.l1);", "                    self.put2(p, at + c.l3 - c.l1);", 1),
    ("                commit = r.max(commit + 1);", """                m.l1.soil(a >> 6);
                m.l1.soil((a + me.size as u64 - 1) >> 6);
                commit = r.max(commit + 1);""", 1),
    ("    pub misst: u64,\n", "    pub misst: u64,\n    pub lines_in: u64,\n    pub lines_out: u64,\n    pub reps: u64,\n", 1),
    # steps of `rep movsb` and `rep stosb`, a byte each, which `insts` leaves out and Callgrind counts
    ("            report.per[id as usize].0 += 1;\n            addr", "            report.per[id as usize].0 += 1;\n            tot.reps += 1;\n            addr", 1),
    ("            tot.misst = m.misst;\n", "            tot.misst = m.misst;\n            (tot.lines_in, tot.lines_out) = (m.lines_in, m.lines_out);\n", 1),
    ("                r.misst += tot.misst - e.misst;\n",
     "                r.misst += tot.misst - e.misst;\n                r.lines_in += tot.lines_in - e.lines_in;\n                r.lines_out += tot.lines_out - e.lines_out;\n                r.reps += tot.reps - e.reps;\n", 1),
])
c = out / "Cargo.toml"
c.write_text(c.read_text().replace('name = "cfe-sim"', 'name = "cfe-sim"\n# a copy: join/meter/price/make.py', 1))
