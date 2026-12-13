#!/usr/bin/env python3
"""The journal's bibliography: every work docs/journal/ cites, and the entries that cite it.

Reads every text file under docs/journal/ (Markdown, CSV, TSV, JSON, plain text and TOML),
finds each reference by a stable identifier (arXiv, DOI, an Electronic Journal of
Combinatorics article, or a publisher's record), and merges what the journal itself says
about each work with the curated metadata in docs/journal/bibliography.toml. Citations by
author and year alone ("Huffman (1952)") are matched to works whose first author and year
agree, or to a curated work's `mentions`; the rest are listed for curation.

Writes docs/site/background/bibliography.md (or --out). The site workflow runs it before
every build, so a new journal entry's references reach the page without anyone running
anything; nothing here ever refuses a journal entry.

Standard library only, deterministic: sorted output, no timestamps, no network.
"""

from __future__ import annotations

import argparse
import csv
import fnmatch
import io
import json
import re
import sys
import tomllib
import unicodedata
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
JOURNAL = ROOT / "docs" / "journal"
CURATED = JOURNAL / "bibliography.toml"
OUT = ROOT / "docs" / "site" / "background" / "bibliography.md"
REPO = "https://github.com/lmmx/mibz2"
SUFFIXES = {".md", ".csv", ".tsv", ".json", ".txt", ".toml"}

# ---------------------------------------------------------------- identifiers

# hosts whose article URLs identify a work; a URL on one of them, query and fragment
# dropped, is the work's identifier when it carries no DOI or arXiv number of its own
PUBLISHERS = (
    "link.springer.com",
    "www.sciencedirect.com",
    "dl.acm.org",
    "ieeexplore.ieee.org",
    "www.cambridge.org",
    "www.numdam.org",
    "ems.press",
    "projecteuclid.org",
    "epubs.siam.org",
    "www.jstor.org",
    "hal.science",
    "hal.archives-ouvertes.fr",
    "cs.uwaterloo.ca/journals/JIS",
    "dmtcs.episciences.org",
    "www.vldb.org/pvldb",
    "openreview.net/forum",
    "proceedings.mlr.press",
    "papers.nips.cc",
    "aclanthology.org",
    "www.mathnet.ru",
    "msp.org",
    "www.worldscientific.com",
    "academic.oup.com",
    "onlinelibrary.wiley.com",
    "www.tandfonline.com",
    "pubs.acs.org",
    "www.nature.com/articles",
    "www.science.org/doi",
    "www.cell.com",
    "pmc.ncbi.nlm.nih.gov/articles",
    "drops.dagstuhl.de",
)

ARXIV = re.compile(
    r"(?:arxiv[\w.\-]*/(?:abs|pdf|html)/|arXiv[: ]\s?|10\.48550/arxiv\.)"
    r"(\d{4}\.\d{4,5}|[a-z][a-z\-]*(?:\.[A-Z]{2})?/\d{7})(?:v\d+)?",
    re.I,
)
DOI = re.compile(r"\b(10\.\d{4,9}/(?:[^\s\"'<>()\[\]{},;|`*\\]|\([^\s()]*\))+)")
EJC = re.compile(r"combinatorics\.org/ojs/index\.php/eljc/article/view/(v\d+i\d+[pr]\d+)", re.I)
# a Dagstuhl paper's storage URL names its DOI suffix: .../LIPIcs.CPM.2020.21/LIPIcs.CPM.2020.21.pdf
DAGSTUHL = re.compile(
    r"drops\.dagstuhl\.de/[^\s\"'<>()\[\]`*|]*?/((?:LIPIcs|OASIcs)\.[A-Za-z]+\.(?:\d{4}\.)?\d+)(?=[/.])"
)
URL = re.compile(r"https?://([^\s\"'<>()\[\]`*|\\]+)")
LINK = re.compile(r"\[([^\]\n]{1,400})\]\(([^)\s]+)\)")
ITALIC_TITLE = re.compile(
    r"(?<!\*)\*[\"“]([^\"”*\n]{8,300})[\"”]\*(?!\*)|[\"“]\*([^*\n]{8,300})\*[\"”]"
)
MENTION = re.compile(
    r"\b((?:[A-Z][\w'’\-]*\s)?[A-Z][\w'’\-]+"
    r"(?:(?:,\s|\sand\s|\s&\s|\s?[–—]\s?)(?:[A-Z][\w'’\-]*\s)?[A-Z][\w'’\-]+)*"
    r"(?:\set\sal\.)?)\s\(((?:19|20)\d\d)[a-z]?\)"
)


def norm_doi(d: str) -> str:
    d = d.split("?")[0].split("#")[0].replace("%28", "(").replace("%29", ")").replace("%2f", "/")
    d = d.lower().rstrip(".:/")
    for tail in (".pdf", "/full", "/abstract", "/pdf", ".html"):
        if d.endswith(tail):
            d = d[: -len(tail)]
    return d


def identifiers(text: str) -> list[tuple[str, int, int]]:
    """Each identifier in text as (key, start, end); keys are 'kind:value'."""
    found: list[tuple[str, int, int]] = []
    taken: list[tuple[int, int]] = []

    def add(key: str, s: int, e: int) -> None:
        if any(s < te and ts < e for ts, te in taken):
            return
        taken.append((s, e))
        found.append((key, s, e))

    for m in ARXIV.finditer(text):
        add("arxiv:" + m.group(1).lower(), m.start(), m.end())
    for m in EJC.finditer(text):
        add("ejc:" + m.group(1).lower(), m.start(), m.end())
    for m in DOI.finditer(text):
        d = norm_doi(m.group(1))
        if d.startswith("10.48550/arxiv."):
            continue  # an arXiv DOI, already read as arXiv
        add("doi:" + d, m.start(), m.end())
    for m in DAGSTUHL.finditer(text):
        add("doi:10.4230/" + m.group(1).lower(), m.start(), m.end())
    for m in URL.finditer(text):
        rest = m.group(1).rstrip(".,:;")
        bare = rest.split("?")[0].split("#")[0].rstrip("/")
        if not any(bare.startswith(p) for p in PUBLISHERS):
            continue
        path = bare.split("/", 1)[1] if "/" in bare else ""
        if not path or len(path) < 6:
            continue  # a host's home page, not a work
        add("url:" + bare, m.start(), m.end())
    return sorted(found, key=lambda f: f[1])


def ejc_number(value: str) -> str:
    """An EJC article id as the journal numbers it: v29i3p41 is 29(3) P3.41, v15i1r83 is 15(1) R83."""
    v, i, kind, n = re.match(r"v(\d+)i(\d+)([pr])(\d+)", value).groups()
    return f"{v}({i}) " + (f"P{i}.{n}" if kind == "p" else f"R{n}")


def link_for(key: str) -> str:
    kind, value = key.split(":", 1)
    if kind == "title":
        return ""
    if kind == "arxiv":
        return f"https://arxiv.org/abs/{value}"
    if kind == "doi":
        return f"https://doi.org/{value}"
    if kind == "ejc":
        return f"https://www.combinatorics.org/ojs/index.php/eljc/article/view/{value}"
    return f"https://{value}"


def label_for(key: str) -> str:
    kind, value = key.split(":", 1)
    if kind == "arxiv":
        return f"arXiv:{value}"
    if kind == "doi":
        return f"doi:{value}"
    if kind == "ejc":
        return f"EJC {ejc_number(value)}"
    return value.split("/", 1)[0]


def year_from(key: str) -> int | None:
    kind, value = key.split(":", 1)
    if kind == "arxiv":
        m = re.match(r"(\d\d)\d\d\.", value) or re.search(r"/(\d\d)\d{5}$", value)
        if m:
            yy = int(m.group(1))
            return 1900 + yy if yy > 90 else 2000 + yy
    if kind == "ejc":
        return 1993 + int(re.match(r"v(\d+)", value).group(1))
    return None


def venue_from(key: str) -> str:
    kind, value = key.split(":", 1)
    if kind == "ejc":
        return "Electronic Journal of Combinatorics " + ejc_number(value).replace(" ", ", ")
    if kind == "arxiv":
        return "arXiv preprint"
    return ""


# ---------------------------------------------------------------- what the journal says

GENERIC = {
    "paper",
    "pdf",
    "read paper",
    "original paper",
    "abstract",
    "html",
    "here",
    "link",
    "preprint",
    "the paper",
    "full text",
    "source",
    "publisher",
    "arxiv",
    "doi",
    "article",
    "journal version",
    "repository",
    "documentation",
    "the preprint",
    "this paper",
}


def clean_title(label: str, key: str) -> str | None:
    t = re.sub(r"\s+", " ", label.replace("`", "").replace("**", "")).strip(" .*_")
    t = re.sub(
        r"^(?:\d+(?:\(\d+\))?\s+)?(?:P\d+\.\d+|R\d+)\s+[—–-]\s+", "", t
    )  # EJC "33(4) P4.22 — ", "17 R164 — "
    low = t.lower()
    value = key.split(":", 1)[1]
    if (
        low in GENERIC
        or len(t) < 8
        or len(t.split()) < 2
        or (value and value in low)
        or t.endswith(":")
        or re.search(r"arxiv|doi\b|https?:|\.pdf\b|^\[|^pdf\b|^paper\b|^read\b", low)
        or re.match(r"^[\w.\-]+\.(org|com|net|de|fr)\b", low)
    ):
        return None
    return t


@dataclass
class Seen:
    """What one place in the journal says about a work."""

    path: str
    title: str | None = None
    authors: str | None = None
    year: int | None = None
    structured: bool = False  # from a CSV row or a JSON record rather than prose


@dataclass
class Work:
    keys: list[str]
    seen: list[Seen] = field(default_factory=list)
    title: str = ""
    authors: str = ""
    year: int | None = None
    venue: str = ""
    source: str = ""
    mentions: set[str] = field(default_factory=set)
    names: set[tuple[str, int, bool]] = field(default_factory=set)  # (surname, year, first author?)
    relations: list[dict] = field(default_factory=list)  # curated: what the reading led to
    note: str = ""


def entry_of(rel: str) -> str:
    """The journal entry a path belongs to: its top-level file or directory."""
    top = rel.split("/", 1)[0]
    return top[:-3] if top.endswith(".md") else top


def read_markdown(rel: str, text: str, out: dict[str, list[Seen]]) -> None:
    for line in text.splitlines():
        ids = identifiers(line)
        if not ids:
            continue
        links = [(m.group(1), m.start(), m.end()) for m in LINK.finditer(line)]
        italic = ITALIC_TITLE.search(line)
        for key, s, e in ids:
            title = None
            for text_, ls, le in links:
                if ls <= s < le:
                    title = clean_title(text_, key)
                    break
            if title is None and len(ids) == 1:
                # one work on the line: a lone linked title or an italic title names it
                named = [clean_title(t, key) for t, _, _ in links]
                named = [t for t in named if t]
                if len(named) == 1:
                    title = named[0]
                elif italic:
                    title = clean_title(next(g for g in italic.groups() if g), key)
            out[key].append(Seen(rel, title=title))


def row_fields(row: dict) -> tuple[str | None, str | None, int | None]:
    low = {str(k).strip().lower(): v for k, v in row.items() if k is not None}
    title = next(
        (low[k] for k in low if k in ("title", "work", "paper", "paper_title", "manuscript title")),
        None,
    )
    authors = next((low[k] for k in low if k in ("authors", "author", "authors_as_shown")), None)
    year = next((low[k] for k in low if k in ("year", "published_year")), None)
    y = None
    if isinstance(year, (int, str)) and re.fullmatch(r"\s*(19|20)\d\d\s*", str(year)):
        y = int(year)
    as_str = lambda v: v if isinstance(v, str) and v.strip() else None  # noqa: E731
    return as_str(title), as_str(authors), y


def read_table(rel: str, text: str, delimiter: str, out: dict[str, list[Seen]]) -> None:
    try:
        rows = list(csv.DictReader(io.StringIO(text), delimiter=delimiter))
    except csv.Error:
        rows = []
    header = {str(k).strip().lower() for k in (rows[0].keys() if rows else []) if k is not None}
    inventory = bool(header & {"title", "manuscript title"}) and any("author" in h for h in header)
    for row in rows:
        cells = " ".join(str(v) for v in row.values() if v)
        ids = identifiers(cells)
        title, authors, year = row_fields(row)
        if not ids and inventory and title and clean_title(title, "title:"):
            # a bibliographic inventory's row with no identifier is still a work, known by its title
            out["title:" + title_key(title)].append(
                Seen(
                    rel,
                    title=clean_title(title, "title:"),
                    authors=authors,
                    year=year,
                    structured=True,
                )
            )
            continue
        if not ids:
            continue
        for key, _, _ in ids:
            t = clean_title(title, key) if title and len({k for k, _, _ in ids}) == 1 else None
            out[key].append(
                Seen(
                    rel,
                    title=t,
                    authors=authors if t else None,
                    year=year if t else None,
                    structured=bool(t),
                )
            )


def walk_json(node, rel: str, out: dict[str, list[Seen]]) -> None:
    if isinstance(node, dict):
        strings = " ".join(v for v in node.values() if isinstance(v, str))
        ids = {k for k, _, _ in identifiers(strings)}
        if ids:
            title, authors, year = row_fields(node)
            for key in sorted(ids):
                t = clean_title(title, key) if title and len(ids) == 1 else None
                out[key].append(
                    Seen(
                        rel,
                        title=t,
                        authors=authors if t else None,
                        year=year if t else None,
                        structured=bool(t),
                    )
                )
        for v in node.values():
            if not isinstance(v, str):
                walk_json(v, rel, out)
    elif isinstance(node, list):
        for v in node:
            walk_json(v, rel, out)


def scan(journal: Path) -> tuple[dict[str, list[Seen]], dict[str, set[str]]]:
    """Every identifier in the journal with what each place says, and every author-year mention."""
    seen: dict[str, list[Seen]] = defaultdict(list)
    mentions: dict[str, set[str]] = defaultdict(set)
    for path in sorted(journal.rglob("*")):
        if (
            not path.is_file()
            or path.suffix not in SUFFIXES
            or path == journal / "bibliography.toml"
        ):
            continue
        rel = path.relative_to(journal).as_posix()
        text = path.read_text(encoding="utf-8", errors="replace")
        if path.suffix == ".json":
            try:
                walk_json(json.loads(text), rel, seen)
            except json.JSONDecodeError:
                read_markdown(rel, text, seen)
        elif path.suffix in (".csv", ".tsv"):
            read_table(rel, text, "\t" if path.suffix == ".tsv" else ",", seen)
        else:
            read_markdown(rel, text, seen)
        if path.suffix == ".md":
            for m in MENTION.finditer(text):
                mentions[f"{m.group(1)} ({m.group(2)})"].add(rel)
    return seen, mentions


# ---------------------------------------------------------------- the curated layer


def load_curated(path: Path) -> dict:
    if not path.is_file():
        return {"work": [], "screens": [], "ignore_mentions": []}
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    data.setdefault("work", [])
    data.setdefault("screens", [])
    data.setdefault("ignore_mentions", [])
    data.setdefault("about", [])
    return data


# what a work led to, strongest first; "mentioned" is every citation and needs no record
KINDS = {
    "shipped": "Shipped",
    "measured": "Measured",
    "implemented": "Implemented",
    "obstruction": "Obstruction established",
    "adopted": "Adopted conceptually",
}


def alias_hits(journal: Path, about: list[dict]) -> dict[str, set[str]]:
    """Journal Markdown files naming a work by a curated alias ("AMAC", "Nishimoto–Tabei")."""
    wanted = [(a["work"], name) for a in about for name in a.get("aliases", [])]
    hits: dict[str, set[str]] = defaultdict(set)
    if not wanted:
        return hits
    patterns = [
        (work, re.compile(r"(?<!\w)" + re.escape(name) + r"(?!\w)")) for work, name in wanted
    ]
    for path in sorted(journal.rglob("*.md")):
        text = path.read_text(encoding="utf-8", errors="replace")
        rel = path.relative_to(journal).as_posix()
        for work, pattern in patterns:
            if pattern.search(text):
                hits[work].add(rel)
    return hits


def fold(name: str) -> str:
    """A surname for comparison: accents, case and a possessive dropped."""
    name = re.sub(r"['’]s$", "", name.strip())
    return "".join(
        c for c in unicodedata.normalize("NFKD", name) if not unicodedata.combining(c)
    ).lower()


def surnames(authors: str) -> list[str]:
    people = [
        p.strip() for p in re.split(r",|;| and | & |\s[–—]\s|–|—", authors.strip()) if p.strip()
    ]
    out = []
    for p in people:
        p = re.sub(r"\bet al\.?$", "", p).strip()
        if p:
            out.append(fold(p.split()[-1]))
    return out


def first_surname(authors: str) -> str:
    names = surnames(authors)
    return names[0] if names else ""


def mention_key(m: str) -> tuple[str, int] | None:
    mm = re.match(r"(.+) \((\d{4})\)$", m)
    if not mm:
        return None
    who = re.split(r"\s[—–]\s", mm.group(1))[
        -1
    ]  # "BWT Inversion — Kärkkäinen, …" names the authors last
    return first_surname(who), int(mm.group(2))


PREPRINT = re.compile(r"preprint|^arxiv", re.I)


def title_key(title: str) -> str:
    """Titles compared for sameness: case, markup, punctuation and a reprint label ignored."""
    t = re.sub(r"^reprint of:\s*", "", title.strip(), flags=re.I)
    t = re.sub(r"\$|\\[a-z]+|[^\w]", "", t.lower())
    return t


def merge(group: list[Work]) -> Work:
    """One work from several records of it: the published record leads, all identifiers kept."""
    lead = sorted(
        group,
        key=lambda w: (
            not w.authors,
            bool(PREPRINT.search(w.venue or "")),
            -(w.year or 0),
            (w.keys or [""])[0],
        ),
    )[0]
    out = Work(keys=[k for w in group for k in w.keys])
    out.title, out.authors, out.year, out.venue, out.source = (
        lead.title,
        lead.authors,
        lead.year,
        lead.venue,
        lead.source,
    )
    for w in group:
        out.seen.extend(w.seen)
        out.mentions |= w.mentions
        out.names |= w.names
    out.keys = sorted(dict.fromkeys(out.keys), key=lambda k: (k.split(":")[0] != "doi", k))
    return out


def assemble(
    seen: dict[str, list[Seen]], mentions: dict[str, set[str]], curated: dict
) -> tuple[list[Work], dict[str, set[str]]]:
    # one Work per curated record, then one per remaining identifier
    by_key: dict[str, Work] = {}
    works: list[Work] = []
    for c in curated["work"]:
        w = Work(keys=list(c.get("ids", [])))
        w.title = c.get("title", "")
        authors = c.get("authors", "")
        w.authors = ", ".join(authors) if isinstance(authors, list) else authors
        w.year = c.get("year")
        w.venue = c.get("venue", "")
        w.source = c.get("source", "")
        w.mentions = set(c.get("mentions", []))
        works.append(w)
        for k in w.keys:
            by_key[k] = w
    for key in sorted(seen):
        if key not in by_key:
            w = Work(keys=[key])
            works.append(w)
            by_key[key] = w
        by_key[key].seen.extend(seen[key])

    for w in works:
        structured = [s for s in w.seen if s.structured and s.title]
        prose = [s for s in w.seen if not s.structured and s.title]
        if not w.title:
            pool = structured or prose
            if pool:
                w.title = Counter(s.title for s in pool).most_common(1)[0][0]
        if not w.authors:
            a = [s.authors for s in structured if s.authors]
            if a:
                w.authors = Counter(a).most_common(1)[0][0]
        if not w.year:
            ys = [s.year for s in structured if s.year] + [
                y for y in (year_from(k) for k in w.keys) if y
            ]
            if ys:
                w.year = Counter(ys).most_common(1)[0][0]
        if not w.venue:
            w.venue = next((v for v in (venue_from(k) for k in w.keys) if v), "")

    for w in works:
        if w.authors and w.year:
            for i, n in enumerate(surnames(w.authors)):
                w.names.add((n, w.year, i == 0))
        for s_ in w.seen:
            if s_.authors and s_.year:
                for i, n in enumerate(surnames(s_.authors)):
                    w.names.add((n, s_.year, i == 0))

    # versions of one work (arXiv, proceedings, journal, a reprint) share a title
    groups: dict[str, list[Work]] = defaultdict(list)
    alone: list[Work] = []
    for w in works:
        key = title_key(w.title) if w.title else ""
        if len(key) >= 16:
            groups[key].append(w)
        else:
            alone.append(w)
    works = alone + [merge(g) if len(g) > 1 else g[0] for _, g in sorted(groups.items())]

    # author-year mentions: a curated `mentions` string, else first author and year
    ignored = set(curated["ignore_mentions"])
    first_of: dict[tuple[str, int], list[Work]] = defaultdict(list)
    any_of: dict[tuple[str, int], list[Work]] = defaultdict(list)
    for w in works:
        for n, y, first in sorted(w.names):
            if first and w not in first_of[(n, y)]:
                first_of[(n, y)].append(w)
            if w not in any_of[(n, y)]:
                any_of[(n, y)].append(w)
    explicit = {m: w for w in works for m in w.mentions}
    unmatched: dict[str, set[str]] = {}
    for m, paths in sorted(mentions.items()):
        if m in ignored:
            continue
        target = explicit.get(m)
        if target is None:
            k = mention_key(m)
            cands = (first_of.get(k) or any_of.get(k) or []) if k else []
            if len(cands) > 1:
                # several works by that author that year: keep those with every named co-author
                who = set(surnames(re.split(r"\s[—–]\s", m.rsplit(" (", 1)[0])[-1]))
                cands = [w for w in cands if who <= {n for n, y, _ in w.names if y == k[1]}]
            target = cands[0] if len(cands) == 1 else None
        if target is not None:
            target.mentions.add(m)
            target.seen.extend(Seen(p) for p in sorted(paths))
        else:
            unmatched[m] = paths
    for a in curated["about"]:
        target = next((w for w in works if a["work"] in w.keys), None)
        if target is not None:
            target.relations.extend(a.get("relations", []))
            target.note = a.get("note", target.note)
    return [w for w in works if w.seen], unmatched


# ---------------------------------------------------------------- the page


def entry_link(entry: str, journal: Path) -> str:
    if (journal / f"{entry}.md").is_file():
        return f"[{entry}]({REPO}/blob/master/docs/journal/{entry}.md)"
    if (journal / entry).is_dir():
        return f"[{entry}]({REPO}/tree/master/docs/journal/{entry})"
    return f"[{entry}]({REPO}/blob/master/docs/journal/{entry})"


def evidence_link(evidence: str) -> str:
    """A relation's evidence: a repository path, or a pull request as #N."""
    if re.fullmatch(r"#\d+", evidence):
        return f"[{evidence}]({REPO}/pull/{evidence[1:]})"
    pinned = re.fullmatch(r"(.+)@([0-9a-f]{7,40})", evidence)
    if pinned:
        # a file kept on a preserved research revision rather than master
        path, sha = pinned.groups()
        return f"[{md_escape(path)} at {sha[:8]}]({REPO}/blob/{sha}/{path})"
    path = ROOT / evidence
    if path.is_dir():
        return f"[{md_escape(evidence)}]({REPO}/tree/master/{evidence})"
    if path.is_file():
        return f"[{md_escape(evidence)}]({REPO}/blob/master/{evidence})"
    return f"{md_escape(evidence)} (not found)"


def relation_lines(w: Work) -> list[str]:
    order = list(KINDS)
    rels = sorted(
        w.relations, key=lambda r: order.index(r["kind"]) if r["kind"] in order else len(order)
    )
    return [
        f"{KINDS.get(r['kind'], r['kind'])}: {md_escape(r.get('note', ''))}"
        + (
            f" ({', '.join(evidence_link(e) for e in ([r['evidence']] if isinstance(r['evidence'], str) else r['evidence']))})"
            if r.get("evidence")
            else ""
        )
        for r in rels
    ]


def md_escape(text: str) -> str:
    return re.sub(r"([\\`*_\[\]<>|])", r"\\\1", text)


def is_screen(w: Work, screens: list[str]) -> bool:
    entries = {entry_of(s.path) for s in w.seen}
    return bool(screens) and all(any(fnmatch.fnmatch(e, g) for g in screens) for e in entries)


def sort_key(w: Work) -> tuple:
    return (-(w.year or 0), (w.title or "~").lower(), w.keys[0] if w.keys else "")


def render_work(w: Work, journal: Path) -> str:
    line = f"**{md_escape(w.title)}**." if w.title else "*Title not recorded.*"
    if w.authors:
        line += f" {md_escape(w.authors)}"
    line += f" ({w.year})." if w.year else " (year unknown)."
    if w.venue:
        line += f" {md_escape(w.venue)}."
    ids = " · ".join(f"[{md_escape(label_for(k))}]({link_for(k)})" for k in w.keys if link_for(k))
    if ids:
        line += f" {ids}"
    entries = sorted({entry_of(s.path) for s in w.seen})
    line += "  \n  Cited in " + ", ".join(entry_link(e, journal) for e in entries) + "."
    for r in relation_lines(w):
        line += "  \n  " + r
    if w.note:
        line += "  \n  Note: " + md_escape(w.note)
    return "- " + line


def render(works: list[Work], unmatched: dict[str, set[str]], curated: dict, journal: Path) -> str:
    screens = curated["screens"]
    cited = sorted((w for w in works if not is_screen(w, screens)), key=sort_key)
    screened = sorted((w for w in works if is_screen(w, screens)), key=sort_key)
    entries = {entry_of(s.path) for w in works for s in w.seen}
    out = [
        "---",
        'description: "Every work mibz2\'s development journal cites, with the entries that cite it."',
        "---",
        "",
        "# Bibliography",
        "",
        "Every work the [development journal](journals.md) cites, generated from",
        f"[docs/journal/]({REPO}/tree/master/docs/journal) on each build of this site. A work is",
        "found by its arXiv number, DOI, Electronic Journal of Combinatorics article or publisher",
        "record, and by author and year where a curated record names it. Titles, authors and",
        "years come from the journal's own text and inventories, from the identifier (an arXiv",
        "number's year, an EJC volume's), or from the curated records in",
        f"[bibliography.toml]({REPO}/blob/master/docs/journal/bibliography.toml), which say where",
        "each was checked. Nothing else is filled in.",
        "",
        f"{len(cited)} works cited and {len(screened)} screened, from {len(entries)} journal entries.",
        "",
    ]
    led = [w for w in works if w.relations]
    if led:
        order = list(KINDS)
        out += [
            "## What the reading led to",
            "",
            "For the works below, a curated record names what each led to: a measured or shipped",
            "change, an implementation, an established obstruction, or a change in understanding,",
            "each with its evidence in the repository. Being cited is not counted: a work in the",
            "same entry as an experiment did not thereby cause it.",
            "",
        ]
        best = lambda w: min(
            order.index(r["kind"]) if r["kind"] in order else len(order) for r in w.relations
        )  # noqa: E731
        for w in sorted(led, key=lambda w: (best(w), sort_key(w))):
            head = f"- **{md_escape(w.title)}**" + (f" ({w.year})" if w.year else "")
            out.append(head + "".join("  \n  " + r for r in relation_lines(w)))
        out.append("")
    out += [
        "## Cited",
        "",
        "Works the journal reads, discusses or relies on, newest first.",
        "",
    ]
    out += [render_work(w, journal) for w in cited]
    if screened:
        out += [
            "",
            "## Screened",
            "",
            "Works listed only in screening tables, such as the survey of the Electronic Journal",
            "of Combinatorics archive: considered for relevance, not read in full.",
            "",
        ]
        out += [render_work(w, journal) for w in screened]
    if unmatched:
        out += [
            "",
            "## Named by author and year, not yet identified",
            "",
            "Citations in the form *Author (year)* that match no work above. Adding a curated",
            "record (with the string under `mentions`) places each one.",
            "",
        ]
        for m in sorted(unmatched, key=str.lower):
            ents = sorted({entry_of(p) for p in unmatched[m]})
            out.append(f"- {md_escape(m)}: " + ", ".join(entry_link(e, journal) for e in ents))
    return "\n".join(out) + "\n"


def build(journal: Path = JOURNAL, curated_path: Path = CURATED) -> str:
    seen, mentions = scan(journal)
    curated = load_curated(curated_path)
    for key, paths in alias_hits(journal, curated["about"]).items():
        seen[key].extend(Seen(p) for p in sorted(paths))
    works, unmatched = assemble(seen, mentions, curated)
    return render(works, unmatched, curated, journal)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--out", type=Path, default=OUT, help="page to write (- for stdout)")
    parser.add_argument("--journal", type=Path, default=JOURNAL)
    parser.add_argument("--curated", type=Path, default=CURATED)
    args = parser.parse_args()
    page = build(args.journal, args.curated)
    if str(args.out) == "-":
        sys.stdout.write(page)
    else:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(page, encoding="utf-8", newline="\n")
        print(f"wrote {args.out.relative_to(ROOT) if args.out.is_relative_to(ROOT) else args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
