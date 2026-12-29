"""Draw the film's YouTube thumbnail, 3840 x 2160: the letters of "banana" as bzip2's sort leaves them, and the way back.

    uv run --no-project --with playwright==1.56.0 python thumbnail/thumbnail.py [OUT]

It writes youtube-thumbnail-yellow.png, the one in use, and youtube-thumbnail-dark.png. The lines are computed, not
placed by hand: each joins a letter of the last column to that same letter in the word. It is an SVG drawn by Chromium
and not one of the film's fframes scenes, because it needs heavier letters and brighter colours than the film has.
YouTube prints the video's length over the bottom right corner, so nothing stands there.
"""

import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORD = "banana"
N = len(WORD)
# Where each sorted rotation starts, the letter before it, and that letter's place in the word
STARTS = sorted(range(N), key=lambda i: WORD[i:] + WORD[:i])
PLACES = [(i - 1) % N for i in STARTS]
LAST = "".join(WORD[p] for p in PLACES)

TILE = {"a": "#2F7DE1", "n": "#12A594", "b": "#8A63E8"}
GOLD, INK, NIGHT, WHITE = "#FFB81C", "#15130F", "#101319", "#fff"
# Background, the first two lines of the title, its last line
LOOKS = {"yellow": (GOLD, INK, INK), "dark": (NIGHT, WHITE, GOLD)}
SIDE, STEP, LEFT, TOP, BOTTOM = 160, 180, 802, 90, 776
TITLE = [("How to", 292, 209), ("undo", 566, 281), ("bzip2", 832, 268)]


def tile(k, y, letter):
    x = LEFT + k * STEP
    return (
        f'<rect x="{x}" y="{y}" width="{SIDE}" height="{SIDE}" rx="{SIDE * 0.12}" fill="{TILE[letter]}"/>'
        f'<text x="{x + SIDE / 2}" y="{y + SIDE / 2}" dy="0.33em" text-anchor="middle" class="tile" '
        f'font-size="{SIDE * 0.86}" fill="{WHITE}">{letter}</text>'
    )


def lines(ground):
    """The longest line is drawn last, so that it crosses over the others."""
    y1, y2 = TOP + SIDE, BOTTOM
    middle = (y1 + y2) / 2
    out = []
    for k in sorted(range(N), key=lambda k: abs(PLACES[k] - k)):
        a, b = (LEFT + j * STEP + SIDE / 2 for j in (k, PLACES[k]))
        path = f'<path d="M{a} {y1 - 6}C{a} {middle + 20} {b} {middle - 20} {b} {y2 + 6}" fill="none"'
        out += [f'{path} stroke="{ground}" stroke-width="66"/>', f'{path} stroke="{TILE[LAST[k]]}" stroke-width="46"/>']
    return "".join(out)


def page(ground, ink, accent):
    title = "".join(
        f'<text x="52" y="{y}" class="title" font-size="{size}" fill="{accent if text == "bzip2" else ink}">{text}</text>'
        for text, y, size in TITLE
    )
    tiles = "".join(tile(k, TOP, c) for k, c in enumerate(LAST)) + "".join(tile(k, BOTTOM, c) for k, c in enumerate(WORD))
    return f"""<!doctype html><meta charset="utf-8"><style>
@font-face {{ font-family: title; src: url({(HERE / "fonts/InterDisplay-Black.otf").as_uri()}) }}
@font-face {{ font-family: tile; src: url({(HERE / "fonts/JetBrainsMono-ExtraBold.ttf").as_uri()}) }}
body {{ margin: 0 }} .title {{ font-family: title; letter-spacing: -.035em }} .tile {{ font-family: tile }}
</style><svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080"><rect width="1920" height="1080" fill="{ground}"/>
{title}{lines(ground)}{tiles}</svg>"""


def main():
    from playwright.sync_api import sync_playwright

    out = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
    out.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CHROMIUM"))
        view = browser.new_page(viewport={"width": 1920, "height": 1080}, device_scale_factor=2)
        source = out / "thumbnail.html"  # a file, so that the page may read the fonts beside it
        for name, look in LOOKS.items():
            source.write_text(page(*look))
            view.goto(source.resolve().as_uri())
            view.evaluate("document.fonts.ready")
            view.screenshot(path=out / f"youtube-thumbnail-{name}.png")
        source.unlink()
        browser.close()


if __name__ == "__main__":
    assert LAST == "nnbaaa" and sorted(PLACES) == list(range(N))
    main()
