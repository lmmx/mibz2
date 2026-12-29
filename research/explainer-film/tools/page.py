"""Write the film's chapter list and transcript into its documentation page.

    python3 tools/page.py            # rewrites the two marked regions and the subtitles
    python3 tools/page.py --check    # says whether they are up to date, writes nothing

Both come from `words json`, which reads the cues that the pictures use.
"""

import argparse
import html
import json
import os
import re
import subprocess
import sys
from pathlib import Path

CRATE = Path(__file__).resolve().parent.parent
SITE = CRATE.parents[1] / "docs" / "site"
PAGE = SITE / "concepts" / "film.md"
SUBTITLES = SITE / "assets" / "film" / "narration.vtt"


def words():
    tool = Path(os.environ.get("CARGO_TARGET_DIR", CRATE / "target")) / "release" / "words"
    if not tool.exists():
        sys.exit(f"{tool} is missing: build it with `cargo build --release --bin words` in {CRATE}")
    return json.loads(subprocess.run([tool, "json"], check=True, capture_output=True, text=True).stdout)


def clock(seconds):
    s = int(seconds + 1e-3)
    return f"{s // 60}:{s % 60:02}"


def chapter_list(chapters, ids):
    rows = [f'<li><a href="#{i}" data-film-time="{c["start"]:g}">{clock(c["start"])} {html.escape(c["name"])}</a></li>'
            for i, c in zip(ids, chapters)]
    return "\n".join(['<ol class="film-chapters">', *rows, "</ol>"])


def transcript(chapters):
    out = ["<details markdown>", "<summary>What the narrator says</summary>", ""]
    for c in chapters:
        out += [f"**{c['name']}**", "", "| time | narrator |", "|---|---|"]
        out += [f"| {clock(q['from'])} | {q['say']} |" for q in c["cues"]]
        out.append("")
    return "\n".join([*out, "</details>"])


def subtitles():
    """The film's subtitles as the page's player needs them: WebVTT, which writes the decimal comma as a point."""
    lines = (CRATE / "narration.srt").read_text().splitlines()
    return "\n".join(["WEBVTT", "", *(x.replace(",", ".") if " --> " in x else x for x in lines), ""])


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--check", action="store_true")
    check = ask.parse_args().check
    chapters = words()["chapters"]
    old = PAGE.read_text()
    # The page has one heading with an address for each chapter, in the film's order, before its other sections
    headings = re.findall(r"^## (.+?) \{#([a-z0-9-]+)\}$", old, flags=re.M)[: len(chapters)]
    for (title, _), c in zip(headings, chapters):
        if title != c["name"]:
            sys.exit(f"the page's section is called {title!r}, the film's chapter {c['name']!r}")
    new = old
    for name, body in (("chapters", chapter_list(chapters, [i for _, i in headings])), ("transcript", transcript(chapters))):
        begin, end = f"<!-- film:begin {name} -->", f"<!-- film:end {name} -->"
        if new.count(begin) != 1 or new.count(end) != 1:
            sys.exit(f"{PAGE.name} must have one region called {name}")
        a, b = new.index(begin) + len(begin), new.index(end)
        new = f"{new[:a]}\n{body}\n{new[b:]}"
    if check:
        if new != old or not SUBTITLES.exists() or SUBTITLES.read_text() != subtitles():
            sys.exit(f"{PAGE} is out of date: python3 tools/page.py")
    else:
        PAGE.write_text(new)
        SUBTITLES.write_text(subtitles())


if __name__ == "__main__":
    main()
