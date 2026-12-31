"""Exercise the generated History page on the full release inventory with Playwright.

Verifies navigation hierarchy, defaults, All-releases overlays, timing-boundary separation,
focus/reset behavior, mobile & desktop SVG bounds/overflow, legacy localStorage migration,
and exact numerical data identity against assets/release-scaling.json.
"""

import argparse
import math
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

SVG_BOUNDS_JS = r"""
() => {
  const problems = [];
  const hero = document.querySelector('#bench-hero');
  if (!hero) return ['missing #bench-hero'];
  for (const svg of hero.querySelectorAll('svg')) {
    const box = svg.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) continue;
    for (const t of svg.querySelectorAll('text')) {
      const r = t.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      if (r.left < box.left - 2 || r.right > box.right + 2 || r.top < box.top - 2 || r.bottom > box.bottom + 2) {
        problems.push(`SVG text out of bounds: "${t.textContent.trim().slice(0, 50)}" (${Math.round(r.left)}..${Math.round(r.right)}, ${Math.round(r.top)}..${Math.round(r.bottom)} vs ${Math.round(box.left)}..${Math.round(box.right)}, ${Math.round(box.top)}..${Math.round(box.bottom)})`);
      }
    }
  }
  return [...new Set(problems)];
}
"""

POINT_VALUES_JS = r"""
() => [...document.querySelectorAll('#bench-hero .bh-scaling-point')].map(el => ({
  release: el.dataset.release,
  thread: el.dataset.thread,
  value: Number(el.dataset.value),
}))
"""

SINGLE_DOT_VALUES_JS = r"""
() => [...document.querySelectorAll('#bench-hero svg circle.bh-dot[data-arm][data-thread][data-value]')].map(el => ({
  arm: el.dataset.arm,
  thread: el.dataset.thread,
  value: Number(el.dataset.value),
}))
"""


def assert_close(actual, expected, tol, label):
    assert abs(actual - expected) <= tol, f"{label}: got {actual}, expected {expected} (tol {tol})"


def exercise(browser, url, output, layout, theme):
    width, height = VIEWPORTS[layout]
    touch = layout.startswith("ipad") or layout == "mobile"
    narrow = width < 560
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
    expect(view_group.get_by_role("radio")).to_have_count(2)
    expect(view_group.get_by_role("radio", name="CI, merge by merge", exact=True)).to_be_visible()
    expect(view_group.get_by_role("radio", name="Release scaling", exact=True)).to_be_visible()

    inventory = page.evaluate("fetch(document.querySelector('#bench-hero').dataset.ws).then(r => r.json())")
    ws_lin = inventory["lineage"][0]
    dp_runs = inventory["decode_parallel"]["runs"]
    dp_lin = inventory["decode_parallel"]["lineage"][0]
    x4_unr = next(g for g in inventory["decode_parallel_x4"]["groups"] if g["placement"] == "Unrestricted")
    x4_pin = next(g for g in inventory["decode_parallel_x4"]["groups"] if g["placement"] == "Pinned sweep")
    x4_sample = next(r for r in inventory["decode_parallel_x4"]["runs"] if r["id"].startswith("20261217T022854Z"))
    im_runs = inventory["in_memory"]["runs"]
    im_rel_runs = [r for r in im_runs if r["kind"] == "release"]
    im_screen = next(r for r in im_runs if r["kind"] == "screen")

    all_button = hero.get_by_role("button", name="All releases", exact=True)
    latest = hero.get_by_role("button", name="Latest release")
    picker = hero.get_by_role("combobox", name="Other release comparisons")
    reset_btn = hero.get_by_role("button", name="Reset focus", exact=True)
    lead = hero.locator(".bh-hero-focus").first

    def select(label, name="View"):
        hero.get_by_role("radiogroup", name=name, exact=True).get_by_role("radio", name=label, exact=True).click()

    def choice(label, group):
        expect(hero.get_by_role("radiogroup", name=group, exact=True).get_by_role("radio", name=label, exact=True)
               ).to_have_attribute("aria-checked", "true")

    def check_layout(stage):
        sw = page.evaluate("document.documentElement.scrollWidth")
        iw = page.evaluate("window.innerWidth")
        assert sw <= iw + 1, f"{layout}/{theme} {stage}: horizontal overflow {sw} > {iw}"
        svg_probs = page.evaluate(SVG_BOUNDS_JS)
        assert not svg_probs, f"{layout}/{theme} {stage}: {svg_probs}"

    def screenshot(name):
        if output:
            page.evaluate("document.fonts.ready")
            if layout == "mobile":
                hero.screenshot(path=output / f"{layout}-{theme}-{name}.png")
            else:
                page.evaluate("window.scrollTo(0, Math.max(0, document.querySelector('#bench-hero').offsetTop - 95))")
                page.screenshot(path=output / f"{layout}-{theme}-{name}.png")

    def check_focus_reset(rel_to_pin):
        # The newest five sit in the legend, older ones in its "Earlier releases" disclosure.
        btn = hero.locator(f'button.bh-ws-item[data-key="{rel_to_pin}"]')
        if not btn.is_visible():
            hero.locator("details.bh-series-archive summary").first.click()
        btn.click()
        expect(btn).to_have_attribute("aria-pressed", "true")
        expect(hero.locator(f'.bh-dp-series[data-release="{rel_to_pin}"]')).to_have_class("bh-rel bh-dp-series is-recent is-on" if btn.evaluate("e => !e.classList.contains('is-muted')") else "bh-rel bh-dp-series is-muted is-on")
        assert hero.locator(".bh-dp-series.is-dim").count() >= 1
        expect(reset_btn).to_be_visible()
        reset_btn.click()
        expect(reset_btn).to_be_hidden()
        assert hero.locator(".bh-dp-series.is-dim").count() == 0
        # Also verify Escape clears focus on a point
        pt = hero.locator(f'.bh-scaling-point[data-release="{rel_to_pin}"]').first
        pt.focus()
        pt.press("Enter")
        expect(reset_btn).to_be_visible()
        pt.press("Escape")
        expect(reset_btn).to_be_hidden()
        assert hero.locator(".bh-dp-series.is-dim").count() == 0

    # --- 1. Release scaling -> Streaming reader (default: All releases) ---
    choice("Release scaling", "View")
    api_group = hero.get_by_role("radiogroup", name="API", exact=True)
    expect(api_group.get_by_role("radio")).to_have_count(3)
    choice("Streaming reader", "API")
    expect(all_button).to_have_attribute("aria-pressed", "true")
    expect(hero.locator(".bh-dp-series")).to_have_count(len(ws_lin["releases"]))
    expect(hero.locator(f'.bh-dp-series[data-release="{ws_lin["releases"][-1]}"]')).to_have_class("bh-rel bh-dp-series is-newest is-recent")
    expect(hero.get_by_text(f"Earlier releases ({len(ws_lin['releases']) - 5})")).to_be_visible()

    # Exact data identity for Streaming Absolute at newest & oldest at 10T
    pts_ws = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
    for rel_i in (0, len(ws_lin["releases"]) - 1):
        rel = ws_lin["releases"][rel_i]
        p10 = ws_lin["per_thread"]["10"]
        expected_mb = p10["anchor_mbps"] / math.exp(p10["x"][rel_i])
        assert_close(pts_ws[(rel, "10")], expected_mb, 0.2, f"streaming abs {rel}@10T")
    check_layout("streaming-all-abs")
    check_focus_reset(ws_lin["releases"][-2])
    if layout in ("desktop", "mobile"):
        screenshot("streaming-all")

    select("Relative", "Scale")
    pts_ws_rel = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
    p10 = ws_lin["per_thread"]["10"]
    last_i = len(ws_lin["releases"]) - 1
    expected_pct = 100 * (math.exp(p10["x"][0] - p10["x"][last_i]) - 1)
    assert_close(pts_ws_rel[(ws_lin["releases"][0], "10")], 0.0, 0.01, "streaming rel base@10T")
    assert_close(pts_ws_rel[(ws_lin["releases"][-1], "10")], expected_pct, 0.1, "streaming rel newest@10T")
    check_layout("streaming-all-rel")

    # Individual-release picker works and orders 0.5.10 before 0.5.9
    options = picker.locator("option").all_text_contents()
    assert len(options) >= 40, options
    assert options.index("0.5.10") < options.index("0.5.9")
    picker.select_option(label="0.5.30")
    expect(lead).to_contain_text("0.5.30")
    expect(hero.get_by_text("Run evidence")).to_be_visible()
    check_layout("streaming-single")
    all_button.click()
    expect(all_button).to_have_attribute("aria-pressed", "true")

    # --- 2. Whole-output decode_parallel (combined x4 + x1 + text + random) ---
    select("Whole-output decode_parallel", "API")
    choice("Wikidata ×4", "Corpus")
    choice("API call (api_s)", "Timing")
    choice("Unrestricted", "Placement")
    expect(all_button).to_have_attribute("aria-pressed", "true")

    # Explicit 10T and 20T only + 10 production workers disclosure
    callout_text = hero.locator(".bh-x4-callout").text_content()
    assert "10T and 20T" in callout_text and "10 production workers" in callout_text, callout_text
    plot = hero.get_by_role("group", name="Wikidata ×4 whole-output decode_parallel", exact=False)
    ticks_x4 = plot.locator("text[data-thread]").all_text_contents()
    assert ticks_x4 == ["10T", "20T"], ticks_x4
    expect(plot.locator(".bh-dp-series")).to_have_count(len(x4_unr["series"]))

    # Exact data identity for every (release, thread) in x4 Unrestricted Absolute
    pts_x4 = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
    for rel, tmap in x4_unr["series"].items():
        for t, cell in tmap.items():
            assert_close(pts_x4[(rel, t)], cell["mb"], 0.01, f"x4 unr abs {rel}@{t}T")
    check_layout("x4-all-abs")
    if layout in ("desktop", "mobile"):
        screenshot("whole-output-x4")

    # Duplicate 0.5.31 runs disambiguated in dropdown
    x4_opts = picker.locator("option").all_text_contents()
    assert sum(1 for o in x4_opts if o.startswith("0.5.31")) == 2 and all("UTC" in o for o in x4_opts if o.startswith("0.5.31")), x4_opts

    # Individual 0.5.32 vs 0.5.31 exact readout check
    picker.select_option(value=x4_sample["id"])
    expect(lead).to_contain_text("5.222 GB/s at 10T")
    expect(lead).to_contain_text("5.227 GB/s at 20T")
    pt32 = hero.locator('.bh-dp-series[data-release="0.5.32"] .bh-scaling-point[data-thread="10"]')
    if touch:
        pt32.tap()
    else:
        pt32.focus()
        pt32.press("Enter")
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("5222 MB/s")
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("160.6 ms API")
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("95%")
    pt32.press("Escape")
    check_layout("x4-single")

    # Back to All releases & check Pinned sweep separately
    all_button.click()
    select("Pinned sweep", "Placement")
    assert plot.locator("text[data-thread]").all_text_contents() == ["4", "10", "20"]
    expect(plot.locator(".bh-dp-series")).to_have_count(len(x4_pin["series"]))
    pts_pin = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
    for rel, tmap in x4_pin["series"].items():
        for t, cell in tmap.items():
            assert_close(pts_pin[(rel, t)], cell["mb"], 0.01, f"x4 pin abs {rel}@{t}T")
    select("Relative", "Scale")
    # Single pinned run provides exact paired 95% CI in Relative mode
    pin_run = next(r for r in inventory["decode_parallel_x4"]["runs"] if r["placement"] == "Pinned sweep")
    pt_pin10 = hero.locator(f'.bh-scaling-point[data-release="{pin_run["new"]}"][data-thread="10"]')
    pt_pin10.focus()
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("95%")
    check_layout("x4-pinned-rel")
    select("Unrestricted", "Placement")
    select("Absolute", "Scale")

    # Wikidata x1: Process wall vs API call (api_s)
    select("Wikidata ×1", "Corpus")
    select("Process wall", "Timing")
    expect(all_button).to_have_attribute("aria-pressed", "true")
    expect(hero.locator(".bh-dp-series")).to_have_count(len(dp_lin["releases"]))
    if not narrow:
        assert hero.locator("svg text[data-thread]").all_text_contents() == ["2", "4", "8", "10", "12", "20"]
    pts_dp_w = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
    for t, rows in dp_lin["per_thread"].items():
        for row in rows:
            assert_close(pts_dp_w[(row["release"], t)], row["mb"], 0.1, f"dp wall abs {row['release']}@{t}T")
    select("Relative", "Scale")
    pts_dp_wr = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
    for t, rows in dp_lin["per_thread"].items():
        for row in rows:
            assert_close(pts_dp_wr[(row["release"], t)], row["since"][0], 0.05, f"dp wall rel {row['release']}@{t}T")
    check_layout("dp-x1-wall-rel")
    if layout == "ipad-landscape" and theme == "default":
        screenshot("whole-output-x1-wall")

    # Switch to API call (api_s): 0.5.25 & 0.5.26 MUST be excluded!
    select("API call (api_s)", "Timing")
    select("Absolute", "Scale")
    api_dp_runs = [r for r in dp_runs if r["corpora"].get("wikidata", {}).get("api")]
    expect(hero.locator(".bh-dp-series")).to_have_count(len(api_dp_runs) + 1)
    assert hero.locator('.bh-dp-series[data-release="0.5.25"]').count() == 0
    assert hero.locator('.bh-dp-series[data-release="0.5.26"]').count() == 0
    if not narrow:
        assert hero.locator("svg text[data-thread]").all_text_contents() == ["1", "2", "4", "8", "10", "12", "16", "20"]
    pts_dp_api = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
    newest_api = api_dp_runs[0]
    for t, mb in newest_api["corpora"]["wikidata"]["api"]["mbps"][newest_api["new"]].items():
        assert_close(pts_dp_api[(newest_api["new"], t)], mb, 0.1, f"dp api abs {newest_api['new']}@{t}T")
    check_layout("dp-x1-api-abs")
    if layout == "desktop" and theme == "default":
        screenshot("whole-output-x1-api")

    # Text and Random in Whole-output: ONLY 0.5.26 vs 0.5.25, never falling back to wikidata
    select("Text", "Corpus")
    expect(lead).to_contain_text("Text, whole-output decode_parallel")
    expect(lead).to_contain_text("0.5.26")
    expect(hero.locator("p.bh-hero-note")).to_contain_text("7,937,675 output bytes")
    dp_0526 = next(r for r in dp_runs if r["new"] == "0.5.26")
    txt_mb = dp_0526["corpora"]["text"]["mbps"]["0.5.26"]
    txt_peak = max(txt_mb, key=lambda t: txt_mb[t])
    expect(hero.locator(".bh-scaling-readout")).to_contain_text(f"{txt_peak} threads: 0.5.26 {round(txt_mb[txt_peak])} MB/s")
    hero.get_by_role("button", name="10 threads", exact=True).focus()
    expect(hero.locator(".bh-scaling-readout")).to_contain_text(f"10 threads: 0.5.26 {round(txt_mb['10'])} MB/s")
    check_layout("dp-text")

    select("Random", "Corpus")
    expect(lead).to_contain_text("Random, whole-output decode_parallel")
    expect(hero.locator("p.bh-hero-note")).to_contain_text("2,000,000 output bytes")
    rnd_mb = dp_0526["corpora"]["random"]["mbps"]["0.5.26"]
    rnd_peak = max(rnd_mb, key=lambda t: rnd_mb[t])
    expect(hero.locator(".bh-scaling-readout")).to_contain_text(f"{rnd_peak} threads: 0.5.26 {round(rnd_mb[rnd_peak])} MB/s")
    check_layout("dp-random")

    # --- 3. In-memory reader (All releases overlay, ZERO stacked cards, 4 deliveries) ---
    def assert_no_milestone(ctx_name):
        expect(hero.locator(".bh-milestone, .bh-milestone-mark")).to_have_count(0)
        # Exclude archived per-release CHANGELOG notes (<aside class="bh-rn">), which legitimately
        # quote 0.5.27's own release notes; check all chart/control/callout text directly.
        chart_text = page.evaluate("""() => {
          const clone = document.querySelector('#bench-hero').cloneNode(true);
          for (const rn of clone.querySelectorAll('.bh-rn')) rn.remove();
          return clone.innerText || clone.textContent || '';
        }""")
        assert "Ringed" not in chart_text, f"{ctx_name}: unexpected 'Ringed' text"
        assert "milestone" not in chart_text.lower(), f"{ctx_name}: unexpected 'milestone' text"
        svg_el = hero.locator(".bh-hero-chart svg")
        svg_text = svg_el.text_content() or ""
        assert "6.30 GB/s" not in svg_text, f"{ctx_name}: unexpected '6.30 GB/s' in SVG"
        assert "milestone" not in svg_text.lower(), f"{ctx_name}: unexpected 'milestone' in SVG"
        dashed_circles = page.evaluate(
            "() => [...document.querySelectorAll('#bench-hero svg circle[stroke-dasharray]')].length"
        )
        assert dashed_circles == 0, f"{ctx_name}: unexpected dashed milestone circle ({dashed_circles})"

    def assert_single_inmem_points(run, corpus_key, label):
        expected_pts = {}
        for arm_key in ("inmem_lent", "inmem", "mem_lent", "mem"):
            for t, mb in (run["corpora"][corpus_key]["mbps"].get(arm_key) or {}).items():
                if mb:
                    expected_pts[(arm_key, t)] = mb
        actual_pts = {(p["arm"], p["thread"]): p["value"] for p in page.evaluate(SINGLE_DOT_VALUES_JS)}
        assert set(actual_pts) == set(expected_pts), f"{label}: dot keys mismatch {set(actual_pts) ^ set(expected_pts)}"
        for key, exp_val in expected_pts.items():
            assert_close(actual_pts[key], exp_val, 0.1, f"{label} {key[0]}@{key[1]}T")

    select("In-memory reader", "API")
    choice("Wikidata ×4", "Corpus")
    expect(all_button).to_have_attribute("aria-pressed", "true")
    choice("In-memory, lent", "Delivery")
    expect(hero.locator(".bh-reader-card")).to_have_count(0)
    expect(hero.locator(".bh-hero-chart svg")).to_have_count(1)
    expect(hero.locator(".bh-dp-series")).to_have_count(len(im_rel_runs))
    # 0.5.27 appears ONCE (release run only, research screen is NOT blended into curves)
    assert hero.locator('.bh-dp-series[data-release="0.5.27"]').count() == 1
    expect(hero.locator(".bh-screen-callout")).to_contain_text("Research screen (separate timing contract)")
    expect(hero.get_by_role("button", name="Inspect 0.5.27 research screen", exact=True)).to_be_visible()
    expect(hero.locator(".bh-screen-callout a")).to_be_visible()
    assert_no_milestone("in-memory-all-initial")

    # Exact duplicate disambiguation in dropdown
    im_opts = picker.locator("option").all_text_contents()
    assert any("0.5.27 · Research screen" in o for o in im_opts), im_opts
    assert sum(1 for o in im_opts if o.startswith("0.5.27")) == 2, im_opts

    # Exact data identity for ALL 4 deliveries × BOTH corpora in Absolute & Relative
    for corpus_label, corpus_key in (("Wikidata ×4", "wikidata-x4"), ("Wikidata ×1", "wikidata")):
        select(corpus_label, "Corpus")
        for deliv_label, arm_key in (
            ("In-memory, lent", "inmem_lent"),
            ("In-memory, Read", "inmem"),
            ("BzReader::parallel, lent", "mem_lent"),
            ("BzReader::parallel, Read", "mem"),
        ):
            select(deliv_label, "Delivery")
            select("Absolute", "Scale")
            assert_no_milestone(f"im-all-{corpus_key}-{arm_key}-abs")
            pts_im = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
            assert len(pts_im) == len(im_rel_runs) * 8, (corpus_key, arm_key, len(pts_im))
            for r in im_rel_runs:
                for t, mb in r["corpora"][corpus_key]["mbps"][arm_key].items():
                    assert_close(pts_im[(r["release"], t)], mb, 0.1, f"im abs {corpus_key} {arm_key} {r['release']}@{t}T")
            if corpus_key == "wikidata-x4" and arm_key == "inmem_lent":
                check_layout("in-memory-x4-lent-abs")
                if layout in ("desktop", "mobile", "ipad-portrait"):
                    screenshot("in-memory-all")
                check_focus_reset("0.5.37")
        select("In-memory, lent", "Delivery")
        select("Relative", "Scale")
        assert_no_milestone(f"im-all-{corpus_key}-rel")
        base_run = im_rel_runs[-1]
        newest_run = im_rel_runs[0]
        pts_im_r = {(p["release"], p["thread"]): p["value"] for p in page.evaluate(POINT_VALUES_JS)}
        for t in ("1", "10", "20"):
            exp_pct = (newest_run["corpora"][corpus_key]["mbps"]["inmem_lent"][t]
                       / base_run["corpora"][corpus_key]["mbps"]["inmem_lent"][t] - 1) * 100
            assert_close(pts_im_r[(newest_run["release"], t)], exp_pct, 0.1, f"im rel {corpus_key}@{t}T")
        check_layout(f"in-memory-{corpus_key}-rel")

    # Text corpus in In-memory: ONLY historical 0.5.27 research screen, NEVER falls back
    select("Text", "Corpus")
    expect(hero.locator(".bh-screen-callout")).to_contain_text("only the historical 0.5.27 research screen")
    expect(hero.locator("h3.bh-run-title")).to_contain_text("0.5.27 · Research screen (separate timing contract) · Text")
    expect(hero.locator("p.bh-hero-note")).to_contain_text("7,937,675 output bytes")
    expect(hero.locator(".bh-scaling-readout")).to_contain_text("541 MB/s lent")
    assert_no_milestone("im-text-screen")
    assert_single_inmem_points(im_screen, "text", "im-text-screen")
    check_layout("in-memory-text-screen")
    if layout in ("desktop", "mobile"):
        screenshot("in-memory-text")

    # Individual release mode preserves full 4-way comparison
    select("Wikidata ×4", "Corpus")
    select("Absolute", "Scale")
    latest.click()
    expect(hero.locator("h3.bh-run-title")).to_contain_text(f"{im_rel_runs[0]['release']} · Release run · Wikidata ×4")
    expect(hero.locator(".bh-hero-chart svg polyline")).to_have_count(4)
    expect(hero.locator("p.bh-hero-note")).to_contain_text("838,800,784 output bytes")
    assert_no_milestone("im-single-latest")
    assert_single_inmem_points(im_rel_runs[0], "wikidata-x4", "im-single-latest")
    check_layout("in-memory-single-4way")
    if layout == "desktop" and theme == "default":
        screenshot("in-memory-single")

    # 0.5.27 release run: no milestone ring/text and y-axis is not inflated by research screen
    im_0527_rel = next(r for r in im_rel_runs if r["release"] == "0.5.27")
    picker.select_option(im_0527_rel["id"])
    expect(hero.locator("h3.bh-run-title")).to_contain_text("0.5.27 · Release run · Wikidata ×4")
    assert_no_milestone("im-single-0527-release")
    assert_single_inmem_points(im_0527_rel, "wikidata-x4", "im-single-0527-release")
    max_0527_val = max(
        mb
        for arm_key in ("inmem_lent", "inmem", "mem_lent", "mem")
        for mb in (im_0527_rel["corpora"]["wikidata-x4"]["mbps"].get(arm_key) or {}).values()
        if mb
    )
    y_ticks_0527 = page.evaluate("""() => {
      const out = [];
      for (const el of document.querySelectorAll('#bench-hero svg text.bh-tick')) {
        if (el.getAttribute('text-anchor') !== 'end') continue;
        const raw = el.textContent.trim().replaceAll(',', '');
        if (/^\\d+(\\.\\d+)?$/.test(raw)) out.push(Number(raw));
      }
      return out;
    }""")
    assert y_ticks_0527, "missing numeric y-axis ticks on 0.5.27 release run"
    # With no milestone projection, top tick stays within one tick step above the run's own max.
    step_0527 = (y_ticks_0527[1] - y_ticks_0527[0]) if len(y_ticks_0527) >= 2 else 1000
    assert max(y_ticks_0527) >= max_0527_val, (y_ticks_0527, max_0527_val)
    assert max(y_ticks_0527) < max_0527_val + step_0527, (
        f"0.5.27 release y-axis appears inflated: ticks={y_ticks_0527}, max_val={max_0527_val}"
    )
    check_layout("in-memory-0527-release")

    # Direct Inspect research screen button from All releases overlay
    all_button.click()
    hero.get_by_role("button", name="Inspect 0.5.27 research screen", exact=True).click()
    expect(hero.locator("h3.bh-run-title")).to_contain_text("0.5.27 · Research screen")
    expect(hero.locator(".bh-hero-chart svg polyline")).to_have_count(4)
    assert_no_milestone("im-screen-4way")
    assert_single_inmem_points(im_screen, "wikidata-x4", "im-screen-4way")
    check_layout("in-memory-screen-4way")

    # --- 4. Keyboard nav, persistence & legacy localStorage migration ---
    select("CI, merge by merge", "View")
    select("Absolute", "Scale")
    view_group.get_by_role("radio", name="CI, merge by merge").press("ArrowRight")
    expect(view_group.get_by_role("radio", name="Release scaling")).to_be_focused()
    choice("In-memory reader", "API")
    select("CI, merge by merge", "View")
    page.reload(wait_until="domcontentloaded")
    choice("CI, merge by merge", "View")
    choice("Absolute", "Scale")

    # Test legacy localStorage keys migrate cleanly
    for legacy, exp_api, exp_corpus in (
        ("ws", "Streaming reader", None),
        ("dp", "Whole-output decode_parallel", "Wikidata ×1"),
        ("x4", "Whole-output decode_parallel", "Wikidata ×4"),
        ("im", "In-memory reader", None),
    ):
        page.evaluate(f"localStorage.setItem('mibz2-bench', JSON.stringify({{tView: '{legacy}'}}))")
        page.reload(wait_until="domcontentloaded")
        choice("Release scaling", "View")
        choice(exp_api, "API")
        if exp_corpus:
            choice(exp_corpus, "Corpus")
        check_layout(f"legacy-{legacy}")

    # --- 5. The landing page's links (?view=): each opens its API's every release over any
    # remembered choice, and the first choice made on the page drops the query ---
    for view, api, corpus in (
        ("streaming", "Streaming reader", "Wikidata ×1"),
        ("decode_parallel", "Whole-output decode_parallel", "Wikidata ×4"),
        ("in_memory", "In-memory reader", "Wikidata ×4"),
    ):
        page.evaluate("localStorage.setItem('mibz2-bench', JSON.stringify({tView: 'ci', imRun: 'x', dpCorpus: 'text'}))")
        page.goto(f"{url}?view={view}", wait_until="domcontentloaded")
        choice("Release scaling", "View")
        choice(api, "API")
        choice(corpus, "Corpus")
        choice("Absolute", "Scale")
        expect(all_button).to_have_attribute("aria-pressed", "true")
        select("Relative", "Scale")
        assert "view=" not in page.url, page.url

    # --- 6. The benchmark pages' own navigation, in sight without the drawer ---
    bar = page.get_by_role("navigation", name="Benchmarks", exact=True)
    page.goto(url, wait_until="domcontentloaded")
    for name in ("Latest release", "Release history", "Competitor comparison", "Performance model", "CI evidence"):
        expect(bar.get_by_role("link", name=name, exact=True)).to_be_in_viewport()
    expect(bar.locator("[aria-current=page]")).to_have_text("Release history")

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
