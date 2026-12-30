#!/usr/bin/env python3
"""Check the documentation site's sources and its built output.

    uv run --no-project -p 3.13 python docs/scripts/check_site.py [--site DIR]

- Every page under docs/site/ is in the nav of zensical.toml, and every nav entry exists.
- Every internal link, image and stylesheet in the built site (default: site/) resolves to
  a file of the build, with its #anchor present, as served under the base path of
  site_url (/mibz2/ on GitHub Pages). This includes the absolute URLs of the link-preview
  tags (og:image, og:url, twitter:image), so a social card that names a missing image fails,
  and the relative data-* URLs (data-src="../...") that a page's script fetches.
- Every nav page has a front-matter description, and is listed once in the llmstxt sections
  of zensical.toml with that same description; the built site has llms.txt, llms-full.txt
  and the page's Markdown copy, and no Markdown copy of any other page.
- Blog posts: a post's front-matter description (the text of its link previews, llms.txt
  and social card) is its dek, word for word; its H1 is its front-matter title; and its card
  on the blog index repeats that title and dek.
- Social cards: every card image exists and was drawn from the text its page has now, as
  recorded in assets/social/cards.json by social_cards.py (rerun it after changing a
  post's title, description or date).
- API coverage: every public module of python/mibz2/ has a reference page with its `:::`
  directive, and every name in each public module's `__all__` (read statically with ast)
  is documented: the built reference has an anchor for it, under that module or, for a
  re-export, under the module it comes from.

Exits with 1 and lists every problem found.
"""

import argparse
import ast
import html
import importlib.util
import json
import re
import sys
import tomllib
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urljoin, urlparse


ROOT = Path(__file__).resolve().parents[2]


def nav_pages(nav):
    """Yield every page path in a zensical nav, at any depth."""
    for entry in nav:
        if isinstance(entry, str):
            yield entry
        elif isinstance(entry, dict):
            for value in entry.values():
                yield from nav_pages([value] if isinstance(value, str) else value)


# Link-preview tags whose content is a URL on the site: the card image and the page itself.
PREVIEW_URLS = {"og:image", "og:url", "twitter:image"}


class Links(HTMLParser):
    """Collect an HTML page's link targets (with link-preview and data-* URLs) and its element ids."""

    def __init__(self):
        super().__init__()
        self.links, self.ids = [], set()

    def handle_starttag(self, tag, attrs):
        """Record the tag's id or anchor name, its href or src, and its relative data-* URLs."""
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        if tag == "a" and attrs.get("name"):
            self.ids.add(attrs["name"])
        if tag == "meta" and (attrs.get("property") or attrs.get("name")) in PREVIEW_URLS:
            if attrs.get("content"):
                self.links.append(attrs["content"])
        for key in ("href", "src"):
            value = attrs.get(key)
            if value and not (tag == "link" and attrs.get("rel") in ("preconnect", "dns-prefetch")):
                self.links.append(value)
        # Zensical rewrites a data-src in a block that also has links, and not in one without.
        self.links += [v for k, v in attrs.items() if k.startswith("data-") and v and v.startswith("../")]


def check_nav(config, problems):
    """Every page is in the nav, and every nav entry exists."""
    docs = ROOT / config["project"]["docs_dir"]
    pages = {
        p.relative_to(docs).as_posix()
        for p in docs.rglob("*.md")
        if p.relative_to(docs).parts[0] != "lean"
    }
    listed = set(nav_pages(config["project"]["nav"]))
    for page in sorted(pages - listed):
        problems.append(f"not in the nav: {page}")
    for page in sorted(listed - pages):
        problems.append(f"in the nav but missing: {page}")


def check_links(config, site, problems):
    """Every internal link of the built site resolves, with its anchor."""
    base = urlparse(config["project"]["site_url"]).path  # "/mibz2/"
    lean_root = site / "lean"
    lean_built = (lean_root / "index.html").exists()
    parsed = {}
    for html_path in site.rglob("*.html"):
        if html_path.relative_to(site).parts[0] == "lean":
            continue
        p = Links()
        p.feed(html_path.read_text(errors="replace"))
        parsed[html_path] = p

    lean_ids_cache = {}

    def target(url_path):
        if not url_path.startswith(base):
            return None
        rel = unquote(url_path[len(base) :])
        path = site / rel
        if url_path.endswith("/") or path.is_dir():
            path = path / "index.html"
        return path

    checked = 0
    for html_path, p in sorted(parsed.items()):
        page_url = base + html_path.relative_to(site).as_posix()
        if page_url.endswith("index.html"):
            page_url = page_url[: -len("index.html")]
        for link in p.links:
            url = urlparse(urljoin("https://host" + page_url, link))
            if (
                urlparse(link).scheme
                and urlparse(link).netloc
                and not link.startswith(config["project"]["site_url"])
            ):
                continue  # external
            if link.startswith(("mailto:", "javascript:", "data:")):
                continue
            path = target(url.path)
            checked += 1
            where = html_path.relative_to(site).as_posix()
            if path is None:
                problems.append(f"{where}: {link} leaves the base path {base}")
                continue
            rel_parts = path.relative_to(site).parts
            if rel_parts and rel_parts[0] == "lean":
                # doc-gen4 output under site/lean/ is built by a separate job when
                # research/lean-bwt/** changes; verify it whenever present, skip otherwise.
                if not lean_built:
                    continue
                if not path.exists():
                    problems.append(f"{where}: {link} -> missing {path.relative_to(site)}")
                elif url.fragment and path.suffix == ".html":
                    if path not in lean_ids_cache:
                        lp = Links()
                        lp.feed(path.read_text(errors="replace"))
                        lean_ids_cache[path] = lp.ids
                    if url.fragment not in lean_ids_cache[path]:
                        problems.append(f"{where}: {link} -> no #{url.fragment}")
                continue
            if not path.exists():
                problems.append(f"{where}: {link} -> missing {path.relative_to(site)}")
            elif url.fragment and path.suffix == ".html":
                ids = parsed[path].ids if path in parsed else set()
                if url.fragment not in ids:
                    problems.append(f"{where}: {link} -> no #{url.fragment}")
    return checked


def check_llms(config, site, problems):
    """Every nav page has a description, listed once in llmstxt, and the built llms files."""
    docs = ROOT / config["project"]["docs_dir"]
    sections = config["project"]["plugins"]["llmstxt"]["sections"]
    listed = [entry for entries in sections.values() for item in entries for entry in item.items()]
    paths = [path for path, _ in listed]
    for page in sorted({p for p in paths if paths.count(p) > 1}):
        problems.append(f"listed more than once in the llmstxt sections: {page}")
    for page in nav_pages(config["project"]["nav"]):
        text = (docs / page).read_text() if (docs / page).exists() else ""
        m = re.match(r'---\n(?:.*\n)*?description: "(.*)"\n(?:.*\n)*?---\n', text)
        if not m:
            problems.append(f"no front-matter description: {page}")
        if page not in paths:
            problems.append(f"not in the llmstxt sections of zensical.toml: {page}")
        elif m and dict(listed)[page] != m.group(1):
            problems.append(f"llmstxt description differs from the front matter: {page}")
    if (site / "index.html").exists():
        for name in ("llms.txt", "llms-full.txt"):
            if not (site / name).exists():
                problems.append(f"no {name} in the built site")
        for page in paths:
            md = md_copy(site, page)
            if not md.exists():
                problems.append(f"no Markdown copy of {page} at {md.relative_to(site)}")
        expected = {md_copy(site, page) for page in paths}
        built_mds = {
            md for md in site.rglob("*.md") if md.relative_to(site).parts[0] != "lean"
        }
        for md in sorted(built_mds - expected):
            page = md.relative_to(site).as_posix()
            problems.append(f"Markdown copy of a page not in the llmstxt sections: {page}")


def plain(text):
    """Text compared as read: entities decoded, word joiners dropped, whitespace collapsed."""
    return " ".join(html.unescape(text).replace("\u2060", "").split())


def social_cards():
    """The card script, whose `cards()` says what each card should show."""
    path = Path(__file__).resolve().parent / "social_cards.py"
    spec = importlib.util.spec_from_file_location("social_cards", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def check_posts(config, problems):
    """Each post's description is its dek, and the blog index repeats its title and dek."""
    blog = ROOT / config["project"]["docs_dir"] / "blog"
    cards = {
        href: (plain(title), plain(dek))
        for href, title, dek in re.findall(
            r'<a class="post-card" href="([^"]+)".*?post-card-title">(.*?)</span>'
            r'.*?post-card-dek">(.*?)</span>',
            (blog / "index.md").read_text(),
            re.S,
        )
    }
    front_matter = social_cards().front_matter
    for post in sorted(blog.glob("*.md")):
        if post.name == "index.md":
            continue
        meta, h1 = front_matter(post)
        title = plain(meta.get("title", ""))
        if h1 and plain(h1) != title:
            problems.append(f"blog/{post.name}: the H1 differs from the front-matter title")
        m = re.search(r"^# .+\n\n((?:.+\n)+?)\{: \.post-dek \}", post.read_text(), re.M)
        if not m:
            continue  # no dek, as on an appendix
        dek = plain(m.group(1))
        if plain(meta.get("description", "")) != dek:
            problems.append(f"blog/{post.name}: the front-matter description differs from the dek")
        if post.name not in cards:
            problems.append(f"blog/index.md has no card for {post.name}")
        else:
            card_title, card_dek = cards[post.name]
            if card_title != title:
                problems.append(
                    f"blog/index.md: the card title for {post.name} differs from its title"
                )
            if card_dek != dek:
                problems.append(f"blog/index.md: the card dek for {post.name} differs from its dek")


def check_kinds(config, problems):
    """Every post's label is a linked kind from social_cards.KINDS, its index card agrees, and
    blog.js and blog.css colour exactly those kinds, in the colours the social cards use."""
    sc = social_cards()
    kinds = sc.KINDS
    blog = ROOT / config["project"]["docs_dir"] / "blog"
    cards = dict(
        re.findall(
            r'<a class="post-card" href="([^"]+)".*?post-card-date">[^<]*·\s*([^<]+?)\s*</span>',
            (blog / "index.md").read_text(),
            re.S,
        )
    )
    for post in sorted(blog.glob("*.md")):
        if post.name == "index.md":
            continue
        found = sc.post_label(post.read_text())
        if not found:
            continue  # no labelled meta line, as on an appendix
        label, linked = found
        if label not in kinds:
            problems.append(
                f"blog/{post.name}: the label {label!r} is not a known kind "
                f"(social_cards.py KINDS: {', '.join(kinds)})"
            )
        elif not linked:
            problems.append(
                f"blog/{post.name}: the label {label!r} must be a link, [{label}](#section), "
                "or its hero and social card lose their kind's colour"
            )
        card = cards.get(post.name)
        if card is not None and card.strip() != label:
            problems.append(
                f"blog/index.md: the card label for {post.name} ({card.strip()!r}) "
                f"differs from the post's ({label!r})"
            )
    # blog.js's own copy of the table
    js = (ROOT / config["project"]["docs_dir"] / "assets/javascripts/blog.js").read_text()
    m = re.search(r"const KINDS = \{(.*?)\};", js, re.S)
    js_kinds = dict(re.findall(r'"([^"]+)":\s*"([^"]+)"', m.group(1))) if m else {}
    if js_kinds != kinds:
        problems.append("assets/javascripts/blog.js: KINDS differs from social_cards.py KINDS")
    # blog.css's light colours, which the social cards' bars copy
    css = (ROOT / config["project"]["docs_dir"] / "assets/stylesheets/blog.css").read_text()
    lines = dict(
        re.findall(r'^\.md-typeset \.post-card\[data-kind="(\w+)"\] \{ --kind-line: (#[0-9a-fA-F]{6}); \}', css, re.M)
    )
    for kind in sorted(set(kinds.values())):
        if kind not in lines:
            problems.append(f"assets/stylesheets/blog.css: no .post-card colour for the kind {kind!r}")
        elif sc.BARS.get(kind, "").lower() != lines[kind].lower():
            problems.append(
                f"social_cards.py BARS[{kind!r}] ({sc.BARS.get(kind)}) differs from blog.css ({lines[kind]})"
            )


def companion_panel(text, role):
    """The body of a post's <div class="post-companion" data-role=ROLE markdown> panel, or None."""
    m = re.search(
        rf'<div class="post-companion" data-role="{role}" markdown>(.*?)</div>', text, re.S
    )
    return m.group(1) if m else None


def check_companions(config, problems):
    """A post and its technical companion are chained on the index and linked both ways.

    On the index, a <div class="post-chain"> holds exactly the main post's card and then the
    companion's, whose data-companion-of names the main post. The main post's
    .post-companion panel (data-role="has-companion") links to the companion; the companion's
    (data-role="companion-of") links back. No panel or data-companion-of appears outside a chain."""
    blog = ROOT / config["project"]["docs_dir"] / "blog"
    index = (blog / "index.md").read_text()
    card = re.compile(r'<a class="post-card" href="([^"]+)"(?: data-companion-of="([^"]+)")?>')
    chained = set()
    for chain in re.findall(r'<div class="post-chain">(.*?)</div>', index, re.S):
        cards = card.findall(chain)
        if len(cards) != 2 or cards[0][1] or not cards[1][1]:
            problems.append(
                "blog/index.md: a post-chain must hold the main post's card, then its companion's "
                "with data-companion-of"
            )
            continue
        (main, _), (companion, of) = cards
        if of != main:
            problems.append(
                f"blog/index.md: {companion}'s data-companion-of names {of}, not the card before it ({main})"
            )
        chained |= {main, companion}
        for post, role, other in ((main, "has-companion", companion), (companion, "companion-of", main)):
            path = blog / post
            if not path.exists():
                continue  # check_links reports the missing page
            panel = companion_panel(path.read_text(), role)
            if panel is None:
                problems.append(
                    f'blog/{post}: no <div class="post-companion" data-role="{role}" markdown> '
                    f"panel linking to {other}"
                )
            elif f"]({other})" not in panel:
                problems.append(f"blog/{post}: its post-companion panel does not link to {other}")
    outside = re.sub(r'<div class="post-chain">.*?</div>', "", index, flags=re.S)
    for href, of in card.findall(outside):
        if of:
            problems.append(f"blog/index.md: {href} has data-companion-of outside a post-chain")
    for post in sorted(blog.glob("*.md")):
        if post.name != "index.md" and post.name not in chained and 'class="post-companion"' in post.read_text():
            problems.append(f"blog/{post.name}: a post-companion panel, but no post-chain on the index")


def check_cards(config, problems):
    """Every card image exists and was drawn from the text its page has now."""
    docs = ROOT / config["project"]["docs_dir"]
    manifest_path = docs / "assets/social/cards.json"
    drawn = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    expected = social_cards().cards(ROOT)
    for image, fields in expected.items():
        if not (docs / image).exists():
            problems.append(f"no card image at {image}: run docs/scripts/social_cards.py")
        elif drawn.get(image) != fields:
            problems.append(
                f"{image} was drawn from other text than its page has now: "
                "run docs/scripts/social_cards.py"
            )
    for image in sorted(set(drawn) - set(expected)):
        problems.append(f"assets/social/cards.json records {image}, which no page uses")


def md_copy(site, page):
    """Where the llmstxt plugin writes the Markdown copy of a page."""
    if page == "index.md" or page.endswith("/index.md"):
        return site / page
    return site / page.removesuffix(".md") / "index.md"


def public_names(path):
    """The module's literal `__all__`, else the names it defines without a leading `_`."""
    body = ast.parse(path.read_text()).body
    for node in body:
        if isinstance(node, ast.Assign) and any(
            isinstance(t, ast.Name) and t.id == "__all__" for t in node.targets
        ):
            return [elt.value for elt in node.value.elts], True
    names = []
    for node in body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            names.append(node.name)
        elif isinstance(node, ast.Assign):
            names += [t.id for t in node.targets if isinstance(t, ast.Name)]
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
            names.append(node.target.id)
    return [n for n in names if not n.startswith("_")], False


def check_api(config, site, problems):
    """Every public module has a reference page, and every exported name an anchor."""
    docs = ROOT / config["project"]["docs_dir"]
    src = ROOT / "python" / "mibz2"
    public = ["mibz2"] + sorted(
        f"mibz2.{p.stem}" for p in src.glob("*.py") if not p.stem.startswith("_")
    )
    directives = {}
    for page in docs.rglob("*.md"):
        for ident in re.findall(r"^::: *([\w.]+)", page.read_text(), re.M):
            directives.setdefault(ident, page.relative_to(docs).as_posix())
    for mod in public:
        if mod not in directives:
            problems.append(f"public module without a `::: {mod}` reference page")
    ids = set()
    for html in (site / "reference").rglob("*.html"):
        p = Links()
        p.feed(html.read_text(errors="replace"))
        ids |= p.ids
    for mod in public:
        path = src / "__init__.py" if mod == "mibz2" else src / f"{mod.split('.')[1]}.py"
        names, declared = public_names(path)
        if not declared:
            print(
                f"note: {mod} has no __all__; checking its {len(names)} public names",
                file=sys.stderr,
            )
        for name in names:
            # a re-export is documented under any public module
            if f"{mod}.{name}" not in ids and not any(f"{m}.{name}" in ids for m in public):
                problems.append(f"{mod}.{name} is in __all__ but not in the API reference")


def main():
    """Run every check and exit non-zero listing the problems found."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--site", default=str(ROOT / "site"))
    args = parser.parse_args()
    config = tomllib.loads((ROOT / "zensical.toml").read_text())
    problems = []
    check_nav(config, problems)
    site = Path(args.site)
    if (site / "index.html").exists():
        checked = check_links(config, site, problems)
        print(f"{checked} internal links checked", file=sys.stderr)
    else:
        problems.append(f"no built site at {site} (zensical build)")
    check_llms(config, site, problems)
    check_posts(config, problems)
    check_kinds(config, problems)
    check_companions(config, problems)
    check_cards(config, problems)
    if (site / "index.html").exists():
        check_api(config, site, problems)
    for problem in problems:
        print(problem)
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
