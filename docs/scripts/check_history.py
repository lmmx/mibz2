"""Exercise the generated History page on the full release inventory with Playwright."""

import argparse
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from look_pages import ROOT, serve

VIEWPORTS = {
    "desktop": (1440, 1000),
    "ipad-portrait": (834, 1194),
    "ipad-landscape": (1194, 834),
    "mobile": (390, 844),
    "wide": (1920, 1080),
}


def exercise(browser, url, output, layout, theme):
    width, height = VIEWPORTS[layout]
    touch = layout.startswith("ipad") or layout == "mobile"
    context = browser.new_context(viewport={"width": width, "height": height}, has_touch=touch)
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    if theme == "slate":
        page.add_init_script("""
          localStorage.setItem('/mibz2/.__palette', JSON.stringify({
            index: 1, color: { scheme: 'slate', primary: 'indigo', accent: 'indigo' }
          }));
        """)
        page.emulate_media(color_scheme="dark")
    page.goto(url, wait_until="domcontentloaded")
    hero = page.locator("#bench-hero")
    view_group = hero.get_by_role("radiogroup", name="View", exact=True)
    all_button = hero.get_by_role("button", name="All releases", exact=True)
    latest = hero.get_by_role("button", name="Latest release")
    picker = hero.get_by_role("combobox", name="Other release comparisons")
    lead = hero.locator(".bh-hero-focus").first
    expect(view_group.get_by_role("radio")).to_have_count(5)
    inventory = page.evaluate(
        "fetch(document.querySelector('#bench-hero').dataset.ws).then(r => r.json())"
    )
    dp_new = inventory["decode_parallel"]["runs"][0]["new"]
    x4_sample = next(
        r for r in inventory["decode_parallel_x4"]["runs"] if r["id"].startswith("20261217T022854Z")
    )

    def select(label, name="View"):
        hero.get_by_role("radiogroup", name=name, exact=True).get_by_role(
            "radio", name=label, exact=True
        ).click()

    def choice(label, group):
        expect(
            hero.get_by_role("radiogroup", name=group, exact=True).get_by_role(
                "radio", name=label, exact=True
            )
        ).to_have_attribute("aria-checked", "true")

    def overflow():
        assert page.evaluate("document.documentElement.scrollWidth <= window.innerWidth"), (
            layout,
            theme,
        )

    def screenshot(name):
        if output:
            page.evaluate("document.fonts.ready")
            page.evaluate(
                "window.scrollTo(0, Math.max(0, document.querySelector('#bench-hero').offsetTop - 105))"
            )
            page.screenshot(path=output / f"{layout}-{theme}-{name}.png")

    select("Release scaling")
    expect(latest).to_be_visible()
    expect(latest).to_have_text(inventory["runs"][0]["ref"])
    options = picker.locator("option").all_text_contents()
    assert len(options) >= 40, options
    assert all("Intel" not in o and len(o) <= 30 for o in options), options
    assert options.index("0.5.10") < options.index("0.5.9")
    expect(lead).to_contain_text("Intel")
    picker.select_option(label="0.5.30")
    expect(lead).to_contain_text("0.5.30")
    all_button.click()
    expect(hero.get_by_text("Earlier releases (")).to_be_visible()
    overflow()
    if layout == "ipad-portrait" and theme == "default":
        screenshot("release-scaling")
    picker.select_option(label="0.5.30")

    select("Whole-output decode_parallel")
    expect(lead).to_contain_text(dp_new)
    expect(lead).to_contain_text("MB/s")
    select("API return", "Timing")
    expect(hero.locator(".bh-hero-note")).to_contain_text("call alone")
    all_button.click()
    for mode in ("Absolute", "Relative"):
        select(mode, "Scale")
        plot = hero.get_by_role("group", name="by requested thread count", exact=False)
        expect(plot).to_be_visible()
        ticks = plot.locator("text[data-thread]").all_text_contents()
        assert len(ticks) >= 2 and ticks == sorted(ticks, key=int), ticks
        assert len(plot.locator(".bh-dp-series[data-release]").all()) >= 3
        expect(
            hero.locator(".bh-scaling-legend").get_by_role("button", name=dp_new)
        ).to_be_visible()
        overflow()
    if layout == "ipad-landscape" and theme == "default":
        screenshot("whole-output-relative")

    select("Whole-output ×4")
    if inventory["decode_parallel_x4"]["runs"][0]["id"] != x4_sample["id"]:
        picker.select_option(value=x4_sample["id"])
    expect(lead).to_contain_text("5.222 GB/s at 10 threads")
    expect(lead).to_contain_text("5.227 GB/s at 20 threads")
    expect(hero.get_by_text("838,800,784 output bytes", exact=False)).to_be_visible()
    point = hero.locator('.bh-dp-series[data-release="0.5.32"] .bh-scaling-point[data-thread="10"]')
    if touch:
        point.tap()
    else:
        point.focus()
        expect(point).to_be_focused()
        point.press("Enter")
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("5222 MB/s")
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("160.6 ms API")
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("95%")
    point.press("Escape")
    all_button.click()
    plot = hero.get_by_role("group", name="by requested thread count", exact=False)
    assert {"10", "20"} <= set(plot.locator("text[data-thread]").all_text_contents())
    assert len(plot.locator(".bh-dp-series").all()) >= 3
    overflow()
    screenshot("wikidata-x4")
    select("Pinned sweep", "Placement")
    assert plot.locator("text[data-thread]").all_text_contents() == ["4", "10", "20"]
    expect(plot.locator(".bh-dp-series")).to_have_count(2)
    select("Unrestricted", "Placement")
    select("Relative", "Scale")

    select("In-memory reader")
    all_button.click()
    cards = hero.locator(".bh-reader-card")
    expected = [r["release"] for r in inventory["in_memory"]["runs"]]
    assert expected == sorted(expected, key=lambda v: tuple(map(int, v.split("."))), reverse=True)
    expect(cards).to_have_count(len(expected))
    assert cards.evaluate_all("(cards) => cards.map(c => c.dataset.release)") == expected
    assert all(c.locator(".bh-hero-chart svg").count() == 1 for c in cards.all())
    expect(cards.last.get_by_role("heading", name="0.5.27 · Research screen")).to_be_visible()
    select("Wikidata ×1", "Corpus")
    expect(cards.first.locator(".bh-hero-focus")).to_contain_text("Wikidata ×1")
    overflow()
    if layout == "desktop" and theme == "default":
        screenshot("in-memory")

    select("CI, merge by merge")
    select("Absolute", "Scale")
    view_group.get_by_role("radio", name="CI, merge by merge").press("ArrowRight")
    expect(view_group.get_by_role("radio", name="Release scaling")).to_be_focused()
    expect(lead).to_contain_text("0.5.30")
    select("Whole-output decode_parallel")
    choice("Relative", "Scale")
    latest.click()
    choice("API return", "Timing")
    select("Whole-output ×4")
    choice("Relative", "Scale")
    expect(all_button).to_have_attribute("aria-pressed", "true")
    select("In-memory reader")
    choice("Wikidata ×1", "Corpus")
    expect(all_button).to_have_attribute("aria-pressed", "true")
    select("CI, merge by merge")
    choice("Absolute", "Scale")

    page.reload(wait_until="domcontentloaded")
    choice("CI, merge by merge", "View")
    choice("Absolute", "Scale")
    select("Whole-output ×4")
    choice("Relative", "Scale")
    overflow()
    assert not errors, errors
    context.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--site", type=Path, default=ROOT / "site")
    parser.add_argument("--url", help="full URL of a deployed History page")
    parser.add_argument("--engine", choices=("chromium", "webkit"), default="chromium")
    parser.add_argument("--chromium", help="path to an installed Chromium binary")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--layout", choices=tuple(VIEWPORTS), action="append")
    args = parser.parse_args()
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
    server, url = (None, args.url) if args.url else serve(args.site)
    if not args.url:
        url += "benchmarks/history/"
    try:
        with sync_playwright() as playwright:
            browser = getattr(playwright, args.engine).launch(executable_path=args.chromium)
            try:
                for layout in args.layout or VIEWPORTS:
                    for theme in ("default", "slate") if layout == "desktop" else ("default",):
                        exercise(browser, url, args.out, layout, theme)
                        print(f"{args.engine}: {layout}, {theme} passed", flush=True)
            finally:
                browser.close()
    finally:
        if server:
            server.shutdown()


if __name__ == "__main__":
    main()
