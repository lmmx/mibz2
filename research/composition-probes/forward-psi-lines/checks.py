"""Re-use the pinned 150-case damage and real column verification caller."""

from pathlib import Path
import sys

from oracle import PRICES, once, pinned

code = once(
    pinned(PRICES + "compare.py"),
    "from build import harness",
    "from oracle import driver\nharness=driver.harness",
)
code = once(
    code,
    'GUARD = ["docs", "articles", "source", "held", "phase", "random", "wikidata"]',
    'GUARD = ["journal-subdirs","vwiki","vclean","phase","random","wikidata"]',
)
code = once(code, 's.startswith("OK ")', 's.startswith(("OK ","REF "))')
code = once(
    code,
    '                    "keys",',
    '                    "refusals",sum(s.startswith("REF ") for s in keys), "keys",',
)
driver_globals = {"__name__": "compare"}
exec(compile(code, "compare.py", "exec"), driver_globals)
driver_globals["check"](Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3:])
