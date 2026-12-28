"""Optional Playwright smoke test of the checked-in reading."""
import argparse
from pathlib import Path

from ground import require
from .edit_pair import STATES
from .subject import HERE, reading


def exercise(page, width, captures):
    page.set_viewport_size({"width": width, "height": 850})
    page.set_content((HERE / "examples/index.html").read_text(encoding="utf-8"))
    if captures:
        captures.mkdir(exist_ok=True, parents=True)
        page.screenshot(path=captures / f"wend-{width}.png")
    data = reading()
    for q in STATES:
        for key, value in [("shared", int(q.shared)), ("name", q.right)]:
            page.locator(f'label:has(input[name="{key}"][value="{value}"])').click()
        for m, mode in enumerate(("default", "thorough")):
            page.locator(f'label:has(input[name="mode"][value="{m}"])').click()
            require(page.inner_text("#report") == data[q.key][mode]["same"], "report")
            require(page.inner_text("#answer").startswith("Yes") == bool(q.hits), "hit")
            require(page.locator('#plate [r="5"]').count() == len(q.legal), "dot count")
            require(page.locator('#plate [r="23"]').count() == 1, "ring")
    for visible in (False, True):
        if visible:
            for summary in page.locator("summary").all():
                summary.click()
        require(page.evaluate("document.documentElement.scrollWidth") == width, "overflow")
    for dots in (4, 2, 4):
        require(page.locator('#first [r="5"]').count() == dots, "x")
        require(page.locator('#second [r="5"]').count() == 4, "y")
        page.click("#toggle")


if __name__ == "__main__":
    from playwright.sync_api import sync_playwright
    p = argparse.ArgumentParser()
    p.add_argument("--browser")
    p.add_argument("--captures", type=Path)
    args = p.parse_args()
    errors = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=args.browser)
        for width in (360, 1080):
            page = browser.new_page()
            page.set_default_timeout(4000)
            page.on("pageerror", lambda error: errors.append(str(error)))
            exercise(page, width, args.captures)
            page.close()
            print("OK", width)
        browser.close()
    require(not errors, errors)
