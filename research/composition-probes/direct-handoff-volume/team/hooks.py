"""Only the local accounting build records identities and enables failure injection."""

from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from stage import once


def install(tree, arm):
    placed = tree / "src/placed"
    root = placed / "contiguous"
    target = root / "budget"
    target.mkdir(exist_ok=True)
    shutil.copyfile(HERE / "check.rs", tree / "examples/handoff.rs")
    path = placed / "contiguous.rs"
    s = path.read_text() + "\n#[doc(hidden)]\npub use budget::trial;\n"
    head = "let scan = " + ("move " if arm == "t" else "") + "|i: usize| {"
    s = once(
        s,
        head,
        head
        + """
        trial::scan(i);
        if trial::hit(2,i) { return None; }
        assert!(!trial::hit(3,i), "injected scan panic");""",
    )
    s = once(
        s, "    Finish(Buffer, &'a mut [u8], u32),", "    Finish(usize, Buffer, &'a mut [u8], u32),"
    )
    s = once(s, "Work::Finish(buf, dst, plan.crc)", "Work::Finish(i, buf, dst, plan.crc)")
    s = once(
        s,
        "Work::Finish(buf, dst, stored) => {",
        """Work::Finish(i, buf, dst, stored) => {
                    assert!(!trial::hit(7,i), "injected finish panic");""",
    )
    s = once(
        s,
        "                    self.state.lock().unwrap().free.push(buf);",
        """                    trial::finished(i,dst.len());
                    self.state.lock().unwrap().free.push(buf);""",
    )
    s = once(
        s,
        "        while let Some(job) = self.take() {",
        """        trial::worker();
        while let Some(job) = self.take() {""",
    )
    line = "                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;"
    s = once(
        s,
        line,
        """                    assert!(!trial::hit(6,i), "injected plan panic");
"""
        + line
        + "\n                    trial::planned(i,bits[i],plan);",
    )
    line = "    fn epoch<'b>(&mut self, state: State<'b>) -> Option<State<'b>> {"
    path.write_text(once(s, line, line + "\n        trial::epoch();"))
    path = root / "budget.rs"
    s = path.read_text() + "\npub mod trial;\n"
    if arm == "t":
        s = once(
            s,
            "        group.run(pool, decode)?;",
            "        trial::epoch();\n        group.run(pool, decode)?;",
        )
    path.write_text(s)
    if arm == "t":
        path = target / "team.rs"
        s = path.read_text()
        for code, key in [
            ("let (done, reports) = sync_channel(workers - 1);", "channel"),
            ("let (assign, jobs) = sync_channel::<Assignment<'team, 'out>>(1);", "channel"),
            ("drop(report);", "reported"),
            ("if let Ok(job) = jobs.recv() {", "accepted"),
        ]:
            s = once(s, code, code + f"\n        trial::{key}();")
        s = once(
            s,
            "            std::thread::Builder::new()",
            """            if trial::hit(1,i) { return None; }
            std::thread::Builder::new()""",
        )
        s = once(
            s,
            "                    if report.send((i, part)).is_err() {",
            """                    if trial::hit(4,i) { return; }
                    if trial::hit(5,i) {
                        drop(jobs);
                        let _ = report.send((i, part));
                        return;
                    }
                    if report.send((i, part)).is_err() {""",
        )
        s = once(
            s,
            "        self.assignments.truncate(others.len());",
            """        trial::retired(self.assignments.len()-others.len());
        self.assignments.truncate(others.len());""",
        )
        path.write_text(s)
    (target / "trial.rs").write_text(
        once(
            (HERE / "trial.rs").read_text(),
            "const REUSED: bool = false;",
            "const REUSED: bool = " + str(arm == "t").lower() + ";",
        )
    )
