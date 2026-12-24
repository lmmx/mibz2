"""Acquire the frozen controls only once both paid designs have been fixed."""

from oracle import PRICES, once, pinned

# Keep the exact dump, window and compression logic from the preceding study.
program = once(
    pinned(PRICES + "controls.py"),
    "from build import BASE, ROOT, git",
    "from oracle import BASE, ROOT, driver\ngit=driver.git",
)
program = once(program, "500_000_000 + 2_100_000_000", "1_734_000_000 + 2_005_000_000")
program = once(program, 'f"u{i:02}"', 'f"v{i:02}"')
program = once(program, 'BASE, "docs"', 'BASE, "docs/journal"')
program = once(program, 'not m.name.startswith("docs/journal/")', 'm.name.count("/") > 2')
program = program.replace("articles.bz2", "vwiki.bz2").replace("docs.bz2", "journal-subdirs.bz2")
program = once(program, '["docs", "articles"]', '["journal-subdirs", "vwiki"]')
program = once(program, 'out / "docs.out"', 'out / "journal-subdirs.out"')
assert "enwiki-20261201-pages-articles.xml.bz2" in program
exec(compile(program, "reserved-controls.py", "exec"))
