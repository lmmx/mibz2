"""Bracket the actual split/flat wire call in the retained-rank worker on training blocks."""
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent))
from stage import once, stage  # noqa: E402

work = Path(sys.argv[1]).resolve()
stage(work, "worker")
f = work / "src/open.rs"
s = f.read_text()
start = s.index("                // SAFETY:", s.index("self.predecessor = Some(flatq::wire_xor_flatq_u16("))
end = s.index("\n            }\n            match self.tour.try_walk_settle(", start)
span = s[start:end]
assert "flatq::wire_fwd_flatq_u16_avx2(" in span
f.write_text(once(s, span, """
                let wire_start = std::time::Instant::now();
""" + span + """
                crate::rank_test::sample_wire(wire_start.elapsed().as_nanos() as usize);
"""))
f = work / "src/lib.rs"
s = f.read_text()
offset = s.index("    let mut arms = [Arm::default(), Arm::default()];")
finish = s.index("\n}", offset)
s = s[:offset] + """
    blocks.retain(|b| b.group == 0);
    assert_eq!(blocks.len(), 117);
    let mut arm = Arm::default();
    arm.run(true, &mut blocks, k, Some(&expected));
    println!("round\\twire_ns");
    for r in 0..11 {
        HITS.store(0, Relaxed);
        WIRE.store(0, Relaxed);
        arm.run(true, &mut blocks, k, None);
        assert_eq!(HITS.load(Relaxed), 117);
        println!("{r}\\t{}",WIRE.load(Relaxed));
    }
}

static WIRE: AtomicUsize = AtomicUsize::new(0);
static HITS: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn sample_wire(ns: usize) {
    WIRE.fetch_add(ns, Relaxed);
    HITS.fetch_add(1, Relaxed);
""" + s[finish:]
s = once(s, "assert_eq!(APPLIED.load(Relaxed), 233);", "assert_eq!(APPLIED.load(Relaxed), 117);")
f.write_text(s)
