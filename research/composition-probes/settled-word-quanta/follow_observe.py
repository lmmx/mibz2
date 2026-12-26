"""F35. Extend the same exactness driver with edge-by-edge checks."""

import batch
from follow_options import rules
from follow_patch import REF
from lab import HERE, append, edit


def observe(src, arm):
    batch.observe(src, REF)
    f = batch.kernel(src)
    settle = f.parent.with_suffix(".rs")
    tests = (HERE / "page_edges.rs").read_text()
    tests = tests.replace(
        'assert_eq!(get("window_open") + get("window_reuse"), get("views"));',
        'assert_eq!(get("fused"), 0);',
    )
    tests = tests.replace("window_open", "views").replace("window_negative_mark", "clamp")
    tests = tests.replace("negative-bias marks", "clamped views").replace("negative", "clamped")
    tests = tests.replace("repeated rebases", "multi-view cases")
    assert "window_" not in tests
    append(f, tests)
    for path, num in ((f, 1), (settle, 2)):
        s = path.read_text()
        assert s.count("prepare(&mut p, k)") == num
        path.write_text(s.replace("prepare(&mut p, k)", "prepare(&mut p, k, &[], 1)"))
    rule = next(x for x in rules() if x.key == arm)
    append(f, (HERE / "follow_edges.rs").read_text().replace("SQ_CUT", str(rule.cut)))
    edit(
        settle,
        "    group::batch_edges();",
        "    group::batch_edges();\n    group::page_edges();\n    group::follow_edges();",
    )
    assert "unsafe {" not in f.read_text()
