"""Make a new copy for trace accounting tests, leaving both timed trees untouched."""

from pathlib import Path
import shutil
import sys

scratch = Path(sys.argv[1]).resolve()
dest = scratch / "test-guarded-ledger"
shutil.copytree(scratch / "copy-guarded", dest)


def edit(file, before, after):
    """Require the exact source before changing a single occurrence."""
    path = dest / file
    text = path.read_text()
    if text.count(before) != 1:
        raise ValueError((path, before))
    path.write_text(text.replace(before, after))


cfg = '    #[cfg(any(test, feature = "trace"))]\n'
bwt = "src/bwt.rs"
edit(bwt, "pub struct Segmented {", "pub struct Segmented {\n" + cfg + "    translated: bool,")
edit(
    bwt,
    "    fn took_cells(&self) -> bool {\n        false\n    }",
    """    fn took_cells(&self) -> bool {
        false
    }

    /// A successful run inversion that did not request the usual LF table.
    #[cfg(any(test, feature = "trace"))]
    fn took_laps(&self) -> bool {
        false
    }""",
)
edit(
    bwt,
    "impl InverseBwt for Segmented {",
    """impl InverseBwt for Segmented {
    #[cfg(any(test, feature = "trace"))]
    fn took_laps(&self) -> bool {
        self.translated
    }""",
)
guard = "        if (65536..=900000).contains(&n)"
edit(
    bwt,
    guard,
    """        #[cfg(any(test, feature = "trace"))]
        { self.translated = false; }
"""
    + guard,
)
edit(
    bwt,
    "if ok {return true}",
    """if ok {
                    #[cfg(any(test, feature = "trace"))]
                    { self.translated = true; }
                    return true
                }""",
)
for name, old, forward in [
    ("cells", "self.state.took", "!self.state.took && self.state.fallback.took_laps()"),
    ("cells_lazy", "self.0.took_cells()", "self.0.took_laps()"),
    ("open", "self.took", "!self.took && self.fallback.took_laps()"),
    (
        "open",
        "self.last_cells && self.cells.took_cells()",
        "if self.last_cells { self.cells.took_laps() } else { self.open.took_laps() }",
    ),
]:
    prior = "    fn took_cells(&self) -> bool {\n        " + old + "\n    }"
    edit(
        "src/" + name + ".rs",
        prior,
        prior + "\n" + cfg + "    fn took_laps(&self) -> bool {\n        " + forward + "\n    }",
    )
edit(
    "src/lib.rs",
    "self.allocation_history.push(trace::AllocationSample {",
    """self.allocation_history.push(trace::AllocationSample {
            translated: route == trace::OutputRoute::Runs && self.inverse.took_laps(),""",
)
edit(
    "examples/occupancy.rs",
    "t.allocations.push(AllocationSample {",
    "t.allocations.push(AllocationSample {\n                translated: false,",
)
trace = "src/trace.rs"
edit(
    trace,
    "pub struct AllocationSample {",
    """pub struct AllocationSample {
    /// Independent of observed capacity. A tableless inversion of run records.
    pub translated: bool,""",
)
edit(
    trace,
    "if s.route != OutputRoute::Cells {",
    "if s.route != OutputRoute::Cells && !s.translated {",
)
# The original capacity-doubling case needs an actual fill. Keep its exact
# sizes and all assertions. Exercise the former periodic data as a new case.
edit(
    trace,
    """            let bytes = if run {
                b"ab".repeat(n / 2)""",
    """            let bytes = if run && name.contains("simd-slack") {
                letters(n / 2, 17).into_iter().flat_map(|x| [x & 1, 2]).collect()
            } else if run {
                b"ab".repeat(n / 2)""",
)
edit(
    trace,
    "let cases: [(&str, Blocks); 5] = [",
    """let cases: [(&str, Blocks); 6] = [
            ("lap-slack", &[(true, 99_992, 9), (true, 100_000, 9)]),""",
)
edit(
    trace,
    'assert_eq!(sample.route, route, "{name}");',
    """assert_eq!(sample.route, route, "{name}");
            assert_eq!(sample.translated, run && !cooperative && !name.contains("simd-slack"), "{name}");
            if !cooperative && name.contains("lap-slack") {
                assert_eq!(get(&sample.buffers, "tt").cap, 0);
            }""",
)
edit(
    trace,
    'let errors = validate_worker(samples, &scratch.buffers(), true);\n        assert!(errors.is_empty(), "{errors:?}");\n        for buffer in ["ll", "tt"]',
    """assert!(samples.iter().any(|s| s.route == OutputRoute::Runs && s.translated));
        let errors = validate_worker(samples, &scratch.buffers(), true);
        assert!(errors.is_empty(), "{errors:?}");
        for buffer in ["ll", "tt"]""",
)
