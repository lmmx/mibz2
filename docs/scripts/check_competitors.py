"""Exercise the Competitor comparison page's i9 results in a browser.

    uv run --no-project -p 3.13 --with playwright==1.56.0 python docs/scripts/check_competitors.py

Checks every drawn marker's position against assets/competitors.json, one scale across the
panels, markers only where a count was measured, the legend, the tooltip by pointer and by
key, the bars' order, widths and values, the matrix's links, and that nothing overflows.
"""

import argparse
from pathlib import Path

from playwright.sync_api import sync_playwright

from look_pages import ROOT, serve

VIEWPORTS = {"desktop": (1440, 1000), "mobile": (390, 844)}
FACETS = """() => [...document.querySelectorAll('.cp-facet')].map(f => ({
  corpus: f.dataset.corpus, base: +f.dataset.base, unit: +f.dataset.unit,
  marks: [...f.querySelectorAll('[data-t]')].map(m => ({
    d: m.parentElement.dataset.d, t: +m.dataset.t, image: m.tagName === 'image',
    x: +(m.getAttribute('cx') ?? +m.getAttribute('x') + m.getAttribute('width') / 2),
    y: +(m.getAttribute('cy') ?? +m.getAttribute('y') + m.getAttribute('height') / 2)})),
  levels: [...f.querySelectorAll('.cp-level')].map(m => ({d: m.dataset.d, y: +m.getAttribute('y1')}))}))"""
OVERFLOW = """() => {
  const doc = document.documentElement, svg = document.querySelector('.cp-plot svg')?.getBoundingClientRect();
  const out = doc.scrollWidth > doc.clientWidth + 1 ? ['the page scrolls sideways'] : [];
  if (svg) for (const t of document.querySelectorAll('.cp-plot text')) {
    const r = t.getBoundingClientRect();
    if (r.width && (r.left < svg.left - 2 || r.right > svg.right + 2)) out.push(`cut off: ${t.textContent}`);
  }
  return out;
}"""


def near(a: float, b: float, tol: float, what: str) -> None:
    assert abs(a - b) <= tol, f"{what}: {a}, expected {b}"


def chart(page, data: dict, contract: str, metric: str, fit: bool = False) -> None:
    """The scaling chart shows exactly the measured figures, at their coordinates."""
    cells, single = data["cells"].get(contract, {}), set(data["single"])
    facets = page.evaluate(FACETS)
    assert [f["corpus"] for f in facets] == [c["id"] for c in data["corpora"] if c["id"] in cells]
    assert fit or len({round(f["unit"], 6) for f in facets}) <= 1, "the panels' scales differ"
    heads = page.locator(".cp-facet").evaluate_all(
        "els => els.map(g => { const r = [...g.querySelectorAll('.cp-head')].map(t => t.getBoundingClientRect());"
        " return [Math.min(...r.map(b => b.top)), Math.max(...r.map(b => b.bottom))]; })"
    )
    for (_, bottom), (top, _) in zip(heads, heads[1:]):
        assert bottom <= top + 1, f"two panels' names overlap: {heads}"
    where: dict[int, float] = {}
    for f in facets:
        want = {
            (d, int(t)): v[metric][0]
            for t, cell in cells[f["corpus"]].items()
            for d, v in cell.items()
        }
        got = {(m["d"], m["t"]): m for m in f["marks"]}
        assert got.keys() == {k for k in want if k[0] not in single}, (
            f"{f['corpus']}: markers without a measurement, or missing"
        )
        for (d, t), m in got.items():
            near(m["y"], f["base"] - want[d, t] * f["unit"], 0.05, f"{f['corpus']} {d} at {t}")
            near(m["x"], where.setdefault(t, m["x"]), 0.05, f"x of {t} workers")
            assert m["image"] == (d == data["us"]), f"{d}'s marker"
        assert {x["d"] for x in f["levels"]} == {d for d, _ in want if d in single}
        for x in f["levels"]:
            near(x["y"], f["base"] - want[x["d"], 1] * f["unit"], 0.05, f"{f['corpus']} {x['d']}")
    if len(where) > 2:
        a, b = min(where), max(where)
        for t, x in where.items():
            near(x, where[a] + (where[b] - where[a]) * (t - a) / (b - a), 0.05, f"x of {t} workers")


def bars(page, data: dict, contract: str, workers: int) -> None:
    """The ranked bars are the cell's figures, quickest first, on one scale."""
    cells = {
        c: f[str(workers)] for c, f in data["cells"].get(contract, {}).items() if str(workers) in f
    }
    panels = page.locator("#i9-bars .cp-panel")
    assert panels.count() == len(cells), f"{contract} at {workers}: {panels.count()} panels"
    top = max((v["gbps"][0] for cell in cells.values() for v in cell.values()), default=0)
    for corpus, cell in cells.items():
        rows = page.locator(f"#i9-{workers}-{contract}-{corpus} li").evaluate_all(
            "els => els.map(e => [e.children[0].textContent, parseFloat(e.children[1].textContent), parseFloat(e.style.getPropertyValue('--w'))])"
        )
        order = sorted(cell, key=lambda d: -cell[d]["gbps"][0])
        assert [r[0] for r in rows] == order, f"{corpus}: {rows}"
        for d, value, width in rows:
            near(value, cell[d]["gbps"][0], 0.0051, f"{corpus} {d}")
            near(width, 100 * cell[d]["gbps"][0] / top, 0.051, f"{corpus} {d}'s bar")


def exercise(browser, url: str, layout: str, theme: str, out: Path | None) -> None:
    width, height = VIEWPORTS[layout]
    context = browser.new_context(
        viewport={"width": width, "height": height}, has_touch=layout == "mobile"
    )
    page = context.new_page()
    errors: list[str] = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(url, wait_until="load")
    page.evaluate("t => document.body.setAttribute('data-md-color-scheme', t)", theme)
    page.wait_for_selector("#i9-bars .cp-sheet")
    data = page.evaluate(
        "async () => (await fetch(new URL(document.getElementById('i9-scaling').dataset.src, location.href))).json()"
    )
    pick = lambda text: page.locator(".cp-controls-chart button", has_text=text).first.click()  # noqa: E731

    for contract, title in data["contracts"].items():
        pick(title)
        if contract not in data["cells"]:
            assert "has not been run" in page.locator("#i9-scaling").inner_text()
            continue
        for metric, label in (
            ("cpu", "CPU time"),
            ("wall", "Wall time"),
            ("rss", "Peak RSS"),
            ("gbps", "Throughput"),
        ):
            pick(label)
            for scale in ("Fit each file", "One scale"):
                pick(scale)
                chart(page, data, contract, metric, fit=scale != "One scale")
                assert not (bad := page.evaluate(OVERFLOW)), bad
        for workers in range(1, 21):
            page.locator("#i9-bars .cp-pills button").nth(workers - 1).click()
            bars(page, data, contract, workers)
        assert not (bad := page.evaluate(OVERFLOW)), bad
    contract = next(iter(data["cells"]))
    pick(data["contracts"][contract])

    # A tap or a pointer on a panel, then the keys
    facet = page.locator(".cp-facet").first
    facet.scroll_into_view_if_needed()
    box = facet.locator(".cp-hit").bounding_box()
    spot = (box["x"] + box["width"] / 2, box["y"] + 5)
    if layout == "mobile":
        page.touchscreen.tap(*spot)
    else:
        page.mouse.move(*spot)
    tip = page.locator(".cp-tip")
    assert tip.is_visible() and "95% interval" in tip.inner_text() and "GB/s" in tip.inner_text()
    if out:
        page.screenshot(path=out / f"{layout}-{theme}-tip.png")
    facet.focus()
    before = tip.inner_text()
    page.keyboard.press("ArrowLeft")
    assert tip.inner_text() != before, "the arrow keys do not move the reading"

    # The legend keeps one decoder, in every panel
    entry = page.locator(".cp-legend button").nth(1)
    name = entry.get_attribute("data-decoder")
    entry.click()
    picked = page.locator(".cp-area.cp-picked").evaluate_all("els => els.map(e => e.dataset.d)")
    assert set(picked) <= {name} and entry.get_attribute("aria-pressed") == "true"
    entry.click()

    # A square of the matrix opens its bars, and its address does too
    cell = page.locator(".cp-matrix a.cp-cell:visible").last
    want = cell.evaluate("e => `i9-${e.dataset.workers}-${e.dataset.contract}-${e.dataset.corpus}`")
    cell.click()
    for again in (False, True):
        if again:
            page.reload(wait_until="load")
            page.wait_for_selector("#i9-bars .cp-sheet")
        assert page.locator(".cp-held").get_attribute("id") == want
        assert page.url.endswith(f"#{want}")
    page.wait_for_timeout(300)
    seen = page.locator(".cp-held").bounding_box()
    assert 0 <= seen["y"] < height, f"the chosen bars are not in view: {seen}"
    if out:
        page.screenshot(path=out / f"{layout}-{theme}-held.png")
    assert not errors, errors
    context.close()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--site", type=Path, default=ROOT / "site")
    parser.add_argument("--url", help="full URL of a deployed Competitor comparison page")
    parser.add_argument("--chromium", help="path to an installed Chromium binary")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
    server, url = (None, args.url) if args.url else serve(args.site)
    if not args.url:
        url += "benchmarks/alternatives/"
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=args.chromium)
        for layout, theme in (("desktop", "default"), ("desktop", "slate"), ("mobile", "default")):
            exercise(browser, url, layout, theme, args.out)
            print(f"{layout}, {theme}: passed", flush=True)
        browser.close()
    if server:
        server.shutdown()


if __name__ == "__main__":
    main()
