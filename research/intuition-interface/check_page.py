"""Optional, headless display tests. Supply a Chromium executable or use Playwright's."""
import argparse
from pathlib import Path
from playwright.sync_api import sync_playwright
from ground import ROOT, require


def exercise(page, folder, ends, width, captures):
    html = (folder / "index.html").read_text()
    page.set_viewport_size({"width": width, "height": 900})
    page.set_content(html)
    require(page.locator(".frame:visible").count() == 1, "one visible frame")
    require(page.locator(".destination").all_text_contents() == ["?", "?"], "premature reveal")
    page.click("#reveal")
    require(page.locator(".destination").all_text_contents() == ends, "endpoints")
    page.locator("#future").fill("9")
    require("still agree" in page.locator("#finding").inner_text(), "nine")
    page.locator("#future").fill("10")
    require("following byte" in page.locator("#finding").inner_text(), "ten")
    require(page.evaluate("document.documentElement.scrollWidth") == width, "page overflow")
    if captures:
        captures.mkdir(exist_ok=True, parents=True)
        page.screenshot(path=captures / f"{folder.name}-{width}.png", full_page=True)
    page.click("#reveal")
    require(page.locator(".tail:visible").count() == 0, "stale future")
    page.click("#play")
    page.wait_for_function("document.querySelector('#frame').value==='1'")
    page.click("#play")
    for index, phase in [(9, "first stop"), (12, "remove"), (13, "replay")]:
        page.locator("#frame").fill(str(index))
        require(page.locator("#phase").inner_text() == phase, "phase")
        require(page.locator(".frame:visible").count() == 1, "scrub")
    page.set_content((folder / "replay.svg").read_text())
    for ms, count in [(10, 0), (3700, 9), (9000, 20)]:
        actual = page.evaluate("""ms=>{
            const s=document.querySelector('svg');
            s.pauseAnimations();s.setCurrentTime(ms/1000);
            return Array.from(s.querySelectorAll('[data-byte]')).filter(
                el=>getComputedStyle(el).visibility==='visible').length;
        }""", ms)
        require(actual == count, f"SVG at {ms} ms, got {actual}")


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--browser")
    p.add_argument("--captures", type=Path)
    p.add_argument("--out", type=Path, default=ROOT / "build")
    opts = p.parse_args()
    with sync_playwright() as api:
        browser = api.chromium.launch(executable_path=opts.browser)
        errors = []
        for width in (360, 1080):
            for folder, rows in [(opts.out, ["2", "1"]), (opts.out / "recut", ["1", "2"])]:
                page = browser.new_page()
                page.set_default_timeout(4000)
                page.on("pageerror", lambda e: errors.append(str(e)))
                exercise(page, folder, rows, width, opts.captures)
                page.close()
                print("OK", folder, width)
        browser.close()
        require(not errors, errors)
