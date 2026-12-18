"""Apply the direct-placement adapter only inside the private staging tree."""
from pathlib import Path
import shutil
import stage

HERE = Path(__file__).resolve().parent


def edit(path, *pairs):
    source = path.read_text()
    for old, new in pairs:
        source = stage.replace_once(source, old, new, f"{path}: {old[:60]}")
    path.write_text(source)


def bridge(src, project, census):
    f = src / "placed/contiguous.rs"
    ptr = """            if ptr as usize >= n {
                return None;
            }"""
    col = "            if s.inverse.invert_in_place(&mut s.ll, &s.counts, ptr) {"
    both = ptr + "\n            buf.select(n);"
    edit(f,
         ("struct Buffer {", """struct Buffer {
    other: Vec<u8>,
    small: bool,"""),
         ("impl Buffer {", """impl Buffer {
    fn select(&mut self, n: usize) {
        if (n <= 4096) != self.small {
            mem::swap(&mut self.pre, &mut self.other);
            self.small = !self.small;
        }
    }
"""),
         (ptr + "\n            buf.pre.reserve", both + "\n            buf.pre.reserve"),
         (ptr + "\n" + col, both + "\n" + col),
         ("                mem::swap(&mut buf.pre, &mut s.ll);",
          """                if buf.small && s.ll.capacity() > 4096 {
                    buf.pre.clear();
                    buf.pre.extend_from_slice(&s.ll);
                } else {
                    mem::swap(&mut buf.pre, &mut s.ll);
                }"""))
    if not project:
        return

    cursor = src / "open/commit.rs"
    (src / "open/commit").mkdir()
    shutil.copy2(HERE / "project.rs", src / "open/commit/project.rs")
    edit(cursor,
         ("pub(super) const TARGET", "mod project;\n\npub(super) const TARGET"),
         ("    Armed(Kernels),", """    Armed(Kernels),
    Project(Kernels),
    Ready(usize, u32),"""),
         ("    pub(super) found: Vec<Run>,", """    pub(super) found: Vec<Run>,
    page_runs: Vec<Run>,
    logical: usize,"""),
         ("            found,", """            found,
            page_runs: Vec::new(),
            logical: 0,"""),
         ("matches!(self.status, Status::Armed(_))",
          "matches!(self.status, Status::Armed(_) | Status::Project(_))"),
         ("        !self.active() || *d - self.at < TARGET || self.settle_slice(front, d, n)",
          """        if !self.active() || *d - self.at < TARGET { return true; }
        if let Status::Project(k) = self.status { return self.project(front, *d, k, false); }
        self.settle_slice(front, d, n)"""),
         ("        !self.active() || *d - self.at < TARGET || self.settle(out, d, top, n, false)",
          """        if !self.active() || *d - self.at < TARGET { return true; }
        if let Status::Project(k) = self.status { return self.project(out, *d, k, false); }
        self.settle(out, d, top, n, false)"""),
         ("        if !self.active() {", """        if let Status::Project(k) = self.status {
            return self.finish_project(d, n, out, k);
        }
        if !self.active() {"""))
    with (src / "open.rs").open("a") as out:
        out.write("\n" + (HERE / "bridge.rs").read_text())
    edit(f,
         ("struct Buffer {", "struct Buffer {\n    projected: Option<u32>,"),
         ("        let ptr = b.orig_ptr;", """        let ptr = b.orig_ptr;
        buf.projected = None;
        let mut ready = None;"""),
         ("            if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k) || buf.pre.len() != n {",
          """            let (ok, projected) = s.inverse.invert_projected(
                &s.runs, n, ptr, &mut buf.pre, k, &mut buf.runs,
            );
            ready = projected;
            if !ok || buf.pre.len() != n {"""),
         ("        let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;",
          """        let len = if let Some((len, sum)) = ready {
            buf.projected = Some(sum);
            len
        } else {
            rle::plan(&buf.pre, &mut buf.runs, k).ok()?
        };"""),
         ("            let sum = !crc::update_with(!0, &self.pre, k);",
          "            let sum = self.projected.unwrap_or_else(|| !crc::update_with(!0, &self.pre, k));"),
         ("            if end - at >= PAGE {", "            if self.projected.is_none() && end - at >= PAGE {"),
         ("        Some(!crc::update_with(sum, &dst[at..], k))",
          "        Some(self.projected.unwrap_or_else(|| !crc::update_with(sum, &dst[at..], k)))"))
    if census:
        edit(f,
             ("            buf.projected = Some(sum);", """            crate::probe::log(9, 1);
            crate::probe::log(10, buf.pre.len());
            buf.projected = Some(sum);"""),
             ("            rle::plan(&buf.pre, &mut buf.runs, k).ok()?",
              """            crate::probe::log(7, buf.pre.len());
            rle::plan(&buf.pre, &mut buf.runs, k).ok()?"""),
             ("        // A literal block is already contiguous.",
              """        if self.projected.is_none() { crate::probe::log(8, dst.len()); }
        // A literal block is already contiguous."""))
