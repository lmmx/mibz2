"""Rebuild a test-only copy with explicit accounting for the new workspace and route."""

from pathlib import Path
import sys

# Reuse only the observer forwarding machinery from the merged sparse-route tests.
# No changes to the test vectors or their growth assertions are taken from that script.
here = Path(__file__).resolve().parent
prefix = (
    (here.parent / "fallback-page-links/ledger.py")
    .read_text()
    .split("# The original capacity-doubling case")[0]
)
prefix = prefix.replace("test-guarded-ledger", "test-strip-ledger").replace(
    "copy-guarded", "copy-strip"
)
prefix = prefix.replace("translated", "used_forward").replace("took_laps", "took_forward")
prefix = prefix.replace("A tableless inversion", "A forward inversion").replace(
    "65536..=900000", "131072..=900000"
)
prefix = prefix.replace(
    "if ok {return true}", "if built && self.forward.walk(out,&mut self.seg) { return true; }"
)
prefix = prefix.replace("if ok {", "if built && self.forward.walk(out,&mut self.seg) {")
env = {}
exec(compile(prefix, "ledger-observer.py", "exec"), env)
edit = env["edit"]
dest = Path(sys.argv[1]).resolve() / "test-strip-ledger"
trace = "src/trace.rs"
bwt = (dest / "src/bwt.rs").read_text()
first = bwt.index("impl InverseBwt for Segmented {")
last = bwt.index("/// The cooperative inverse BWT", first)
part = bwt[first:last]
needle = 'let mut v = vec![Buffer::of("tt", &self.tt.0)];'
assert part.count(needle) == 1
edit(
    "src/bwt.rs",
    part,
    part.replace(
        needle,
        needle
        + """
        if self.forward.bytes() > 0 {
            v.push(self.forward.retained());
        }""",
    ),
)
with (dest / "src/bwt/forward.rs").open("a") as f:
    f.write("""
#[cfg(any(test, feature="trace"))]
impl Forward {
    pub(super) fn retained(&self) -> crate::trace::Buffer {
        crate::trace::Buffer {
            name: "forward.workspace",
            len: (self.arena.len()+self.ramp.len()+self.tag.len())*2
                + self.pieces.len()*std::mem::size_of::<Piece>()
                + self.marks.len()*std::mem::size_of::<Mark>(),
            cap: self.bytes(),
        }
    }
}
""")
edit(
    trace,
    "pub struct WorkerNeeds {",
    """pub struct WorkerNeeds {
    /// At least one successful forward construction since worker creation.
    pub forward: bool,""",
)
edit(
    trace,
    "self.rows = self.rows.max(s.rows);",
    """self.rows = self.rows.max(s.rows);
        self.forward |= s.used_forward;""",
)
edit(
    trace,
    "let needs = s.worker.unwrap_or(WorkerNeeds {",
    """let needs = s.worker.unwrap_or(WorkerNeeds {
        forward: false,""",
)
edit(
    trace,
    "let segmented = rows >= crate::bwt::MIN_SEGMENTED;",
    """let segmented = s.worker.map_or(rows, |w|w.tt_rows) >= crate::bwt::MIN_SEGMENTED;""",
)
edit(
    trace,
    "let entries = ledger(&settings);",
    """let entries = ledger(&settings);
        // The real vector capacity must cover every fixed reservation.
        // Account for retained scratch even after an ordinary fallback.
        let mut seen=false;
        for b in buffers.iter().filter(|b| b.name == "forward.workspace") {
            seen = true;
            if b.len > b.cap || b.cap > 2_424_832 || (needs.forward && b.cap < 2_380_158) {
                errors.push(format!("sample {sample}: forward bytes {} / {}", b.len,b.cap));
            }
        }
        if needs.forward && !seen { errors.push(format!("sample {sample}: missing forward workspace")); }
        if check_segments && needs.tt_rows < crate::bwt::MIN_SEGMENTED && needs.forward {
            if buffers.iter().any(|b| b.name=="seg.starts" && b.cap!=0) {
                errors.push(format!("sample {sample}: unexpected backward anchors"));
            }
        }""",
)
# A successful forward run of 600,000 rows must not claim any backward storage.
edit(
    trace,
    'assert_eq!(sample.route, route, "{name}");',
    """assert_eq!(sample.route, route, "{name}");
            assert_eq!(sample.used_forward, run && !cooperative && n>=131072, "{name}");
            if sample.used_forward {
                let actual = get(&sample.buffers,"forward.workspace");
                assert_eq!(actual.cap, 2_380_158, "{name}");
                let mut bad=scratch.buffers();
                bad.iter_mut().find(|b| b.name=="forward.workspace").unwrap().cap=0;
                assert!(!validate_worker(samples, &bad,true).is_empty());
                if samples.len()==1 { assert_eq!(get(&sample.buffers,"tt").cap,0); }
            }""",
)
edit(
    trace,
    "if sequence.iter().any(|s| s.1 == 800_000) {",
    """if sequence.iter().any(|s| s.1 == 800_000) && !cooperative {
                // This arm reserves the exact output capacity before redirecting.
                assert_eq!(get(&scratch.buffers(),"ll").cap,800_000,"forward exact reserve witness");
            } else if sequence.iter().any(|s| s.1 == 800_000) {""",
)
edit(
    trace,
    'let errors = validate_worker(samples, &scratch.buffers(), true);\n        assert!(errors.is_empty(), "{errors:?}");\n        for buffer in ["ll", "tt"]',
    """assert!(samples.iter().any(|s| s.route == OutputRoute::Runs && s.used_forward));
        let errors = validate_worker(samples, &scratch.buffers(), true);
        assert!(errors.is_empty(), "{errors:?}");
        for buffer in ["ll", "tt"]""",
)
