"""F32. Add the edit oracle and changed stop/count witnesses to the exactness build."""

import batch
from lab import HERE, append, edit
from reuse_trial import REF


def observe(src, arm):
    batch.observe(src, REF)
    root = src / "src/open"
    f = root / "interval_rle.rs"
    layout = root / "sq_layout.rs"
    multi = "true" if arm == "OneElseFull" else "false"
    edit(
        f,
        "    let saved_codes = o.lens.len();",
        """    let snapshot = o.edges[..m].to_vec();
    let saved_codes = o.lens.len();""",
    )
    edit(
        f,
        "    if decline_reason != 0 {\n        for &(row, e)",
        """    verify_changes(o, n, bits, final_n, stop, saved_codes, saved_spelling, decline_reason, &snapshot);
    if decline_reason != 0 {
        for &(row, e)""",
    )
    edit(
        f,
        "        o.spelling.truncate(saved_spelling);",
        """        o.spelling.truncate(saved_spelling);
        assert_eq!(&o.edges[..m], &snapshot);
        assert_eq!(o.inline16.len(), saved_codes);
        assert_eq!(o.lens.len(), saved_codes);
        assert_eq!(o.spelling.len(), saved_spelling);""",
    )
    append(f, f"const SQ_MULTI: bool = {multi};\n" + (HERE / "reuse_witness.rs").read_text())
    for old, new in [
        ("assert_eq!(o.lens.len(), dense + 2);", "assert_eq!(o.lens.len(), dense + 1);"),
        (
            "assert_eq!(o.edges[11] >> bits, (dense + 1) as u32);",
            "assert_eq!(o.edges[11] >> bits, dense as u32);",
        ),
        ("assert_eq!(o.lens.len(), before + 2);", "assert_eq!(o.lens.len(), before + 1);"),
        (
            "    exact_classes();",
            "    exact_classes();\n    spill_limits();\n    many_empty();\n    reuse_limits();",
        ),
    ]:
        edit(layout, old, new)
    tests = (HERE / "spill_limits.rs").read_text()
    a = tests.index("    // Both raw and edited placement failure count.")
    b = tests.index("fn many_empty()", a)
    tests = (
        tests[:a]
        + """    println!("sparse stop 298 terminal, retry, multiple-hit and residual cases");
}

"""
        + tests[b:]
    )
    tests = tests.replace("SLOTS + if OMIT { 0 } else { rows }", "SLOTS + 1")
    append(layout, f"const OMIT: bool = false;\nconst SQ_MULTI: bool = {multi};\n" + tests)
    append(layout, (HERE / "reuse_limits.rs").read_text())
    for path in (f, layout):
        assert "unsafe {" not in path.read_text() and "#![forbid(unsafe_code)]" in path.read_text()
