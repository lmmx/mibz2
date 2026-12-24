"""The site's social cards: the 1200 × 630 images link previews show (Open Graph, Twitter).

docs/overrides/main.html puts a page's card in its <head>: the page's front-matter `image`
if it has one, else the site's default card, docs/site/assets/social/default.png.

This script draws the default card (the site's description and how to install mibz2) and a card for each
blog post whose front matter names an `image` under assets/social/ (the post's title, its
description and its date), each beside the home page's illustration. Each card is an HTML
page rendered to PNG by headless Chromium. It records the text each card was drawn from in
assets/social/cards.json, which check_site.py compares with the pages, so a card left stale
by a changed title, description or date fails the check.

Run from the repository root, with a Chromium or Chrome binary:

    python docs/scripts/social_cards.py [--chrome PATH]

The binary is found on PATH (headless_shell, chromium, chromium-browser, google-chrome,
chrome) unless --chrome or the CHROME environment variable names one. Prefer the headless
shell (chrome-headless-shell): full Chrome's headless mode can render a viewport shorter
than --window-size, cutting off the card's foot.
"""

import argparse
import html
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from datetime import date
from pathlib import Path

SITE = Path("docs/site")
OUT = SITE / "assets/social"
HERO = SITE / "assets/images/hero.svg"
W, H = 1200, 630

PAGE = """<!doctype html>
<html><head><meta charset="utf-8">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@400;600&display=block">
<style>
  html, body {{ margin: 0; width: {w}px; height: {h}px; overflow: hidden; }}
  body {{
    position: relative; background: #fbfaf7; color: #1c1c1a;
    font-family: "IBM Plex Sans", "Inter", sans-serif;
  }}
  .text {{
    position: absolute; left: 76px; top: 64px; bottom: 70px; width: 700px;
    display: flex; flex-direction: column;
  }}
  .kicker {{ font-size: 28px; font-weight: 600; color: #0f6e74; letter-spacing: 0.01em; }}
  .kicker span {{ color: #8a8983; font-weight: 400; }}
  h1 {{
    margin: 26px 0 0; font-size: {title_px}px; line-height: 1.12; font-weight: 600;
    letter-spacing: -0.01em;
    display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden;
  }}
  p {{
    margin: 26px 0 0; font-size: {dek_px}px; line-height: 1.38; color: #5d5c56;
    display: -webkit-box; -webkit-line-clamp: {dek_lines}; -webkit-box-orient: vertical; overflow: hidden;
  }}
  .foot {{ margin-top: auto; font-size: 24px; color: #8a8983; }}
  .hero {{ position: absolute; right: 30px; top: 50%; width: 400px; transform: translateY(-50%); }}
  .bar {{ position: absolute; left: 0; right: 0; bottom: 0; height: 12px; background: {bar}; }}
</style></head>
<body>
  <div class="text">
    <div class="kicker">mibz2<span>{section}</span></div>
    <h1>{title}</h1>
    <p>{description}</p>
    <div class="foot">{foot}</div>
  </div>
  <img class="hero" src="{hero}" alt="">
  <div class="bar"></div>
</body></html>
"""


def front_matter(path):
    """A page's front matter (flat `key: value` lines) and its first H1."""
    text = path.read_text()
    meta = {}
    m = re.match(r"---\n(.*?)\n---\n", text, re.S)
    if m:
        for line in m.group(1).splitlines():
            key, _, value = line.partition(":")
            meta[key.strip()] = value.strip().strip('"')
    h1 = re.search(r"^# (.+)$", text, re.M)
    return meta, h1.group(1).strip() if h1 else None


def find_chrome(arg):
    """The Chromium binary: --chrome, else $CHROME, else the first found on PATH."""
    for candidate in (arg, os.environ.get("CHROME")):
        if candidate:
            return candidate
    for name in (
        "headless_shell",
        "chrome-headless-shell",
        "chromium",
        "chromium-browser",
        "google-chrome",
        "chrome",
    ):
        if found := shutil.which(name):
            return found
    sys.exit("no Chromium found: pass --chrome PATH or set CHROME")


# A post's label (the last item of its meta line) and its kind. This is the one table:
# check_site.py reads it, and fails if blog.js's KINDS or blog.css's kind colours drift from it.
KINDS = {
    "Research result": "result",
    "Research synthesis": "synthesis",
    "Research in progress": "progress",
    "Work in progress": "progress",
    "Investigation in progress": "progress",
    "Open question": "question",
    "Meta": "meta",
}

# The meta line's label: `· [Label](#section)` before `{: .post-meta }`. A label must be a link
# to its post's closing section; check_site.py fails an unlinked one, which nothing would colour.
META_LABEL = re.compile(r"·\s*(\[([^\]]+)\]\([^)]*\)|([^·\n\[]+?))\s*\n\{: \.post-meta \}")

# a post's kind sets the colour of the card's bottom bar: the light scheme's colours in
# docs/site/assets/stylesheets/blog.css (its .post-card --kind-line), which check_site.py compares
BARS = {
    "result": "#1b7339",
    "synthesis": "#0b6e70",
    "progress": "#965700",
    "question": "#6a3db3",
    "meta": "#2155ad",
}
DEFAULT_BAR = "#0f6e74"


def render(chrome, out, **fields):
    """Render one card (section, title, description, foot, kind) to the PNG `out`."""
    bar = BARS.get(fields.pop("kind", None), DEFAULT_BAR)
    fields = {k: html.escape(str(v)) for k, v in fields.items()}
    title = len(fields["title"])
    title_px = 66 if title <= 30 else 60 if title <= 70 else 46
    # a one-line headline leaves room for a larger dek over four lines; a longer title keeps
    # the dek to three lines so it never crowds the foot
    if title <= 30:
        dek_px, dek_lines = 33, 4
    else:
        dek_px, dek_lines = 28, 3
    page = PAGE.format(
        w=W,
        h=H,
        bar=bar,
        title_px=title_px,
        dek_px=dek_px,
        dek_lines=dek_lines,
        hero=HERO.resolve().as_uri(),
        **fields,
    )
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "card.html"
        src.write_text(page)
        subprocess.run(
            [
                chrome,
                "--headless",
                "--no-sandbox",
                "--hide-scrollbars",
                "--disable-gpu",
                "--force-device-scale-factor=1",
                f"--window-size={W},{H}",
                "--virtual-time-budget=10000",
                f"--screenshot={out.resolve()}",
                src.as_uri(),
            ],
            check=True,
            capture_output=True,
        )
    print(f"wrote {out}")


MANIFEST = OUT / "cards.json"
DEFAULT_DESCRIPTION = (
    "Block-parallel bzip2 decoding, byte for byte with libbzip2, from "
    "Python and Rust: pip install mibz2, cargo add mibz2."
)


def post_label(text):
    """The label on a post's meta line, and whether it is a link: (label, linked), or None."""
    m = META_LABEL.search(text)
    if not m:
        return None
    return (m.group(2).strip(), True) if m.group(2) else (m.group(3).strip(), False)


def post_kind(post):
    """The post's kind, from the label on its meta line (KINDS)."""
    found = post_label(post.read_text())
    return KINDS.get(found[0]) if found else None


def cards(root=Path(".")):
    """Every card to draw: its PNG path (relative to the site) and the text it shows."""
    config = tomllib.loads((root / "zensical.toml").read_text())["project"]
    # A card shows the published address: a PR preview build rewrites site_url to its
    # pr-preview/pr-<n>/ path, which no card should carry.
    site_url = re.sub(r"pr-preview/pr-\d+/$", "", config["site_url"])
    host = re.sub(r"^https?://|/$", "", site_url)
    out = {
        "assets/social/default.png": dict(
            section="", title=config["site_description"], description=DEFAULT_DESCRIPTION, foot=host
        )
    }
    # A technical companion's kicker names its main post: the index chains the pair, the
    # companion's card naming its main post in data-companion-of (check_site.py check_companions).
    index = (root / SITE / "blog" / "index.md").read_text()
    companion_of = dict(
        re.findall(r'<a class="post-card" href="([^"]+)" data-companion-of="([^"]+)">', index)
    )
    for post in sorted((root / SITE / "blog").glob("*.md")):
        meta, title = front_matter(post)
        image = meta.get("image")
        if not image:
            continue
        if not image.startswith("assets/social/"):
            sys.exit(f"{post}: the card must be under assets/social/, not {image}")
        day = date.fromisoformat(post.name[:10])
        out[image] = dict(
            section=(
                f" · Companion to {front_matter(post.parent / companion_of[post.name])[1]}"
                if post.name in companion_of
                else " · Research blog"
            ),
            title=title,
            description=meta["description"],
            foot=f"{host} · {day.day} {day:%B %Y}",
        )
        kind = post_kind(post)
        if kind:
            out[image]["kind"] = kind
    return out


def main():
    """Draw the default card and each blog post's card, and record what each shows."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--chrome", help="the Chromium or Chrome binary")
    chrome = find_chrome(parser.parse_args().chrome)
    OUT.mkdir(parents=True, exist_ok=True)
    drawn = cards()
    for image, fields in drawn.items():
        render(chrome, SITE / image, **fields)
    MANIFEST.write_text(json.dumps(drawn, indent=2, ensure_ascii=False, sort_keys=True) + "\n")
    print(f"wrote {MANIFEST}")


if __name__ == "__main__":
    main()
