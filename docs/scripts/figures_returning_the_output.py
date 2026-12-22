#!/usr/bin/env python3
"""The figure for "When returning the output becomes the bottleneck" (blog, 22 December 2026).

    python3 docs/scripts/figures_returning_the_output.py POST.md

Replaces the line after `<!-- fig:who-pays -->` in POST.md with the figure's one-line <svg>.

Conceptual, drawn from the source at each release: src/whole.rs (0.5.26, 0.5.27) and
src/placed/contiguous.rs (0.5.31 to 0.5.33), and the caller-owned buffer of the matched VM runs.
A bar's length stands for elapsed time and a bar is one thread, so splitting a job shortens it
without shrinking its area. Lengths are not measurements.
"""

import pathlib
import re
import sys

BUILD, KERNEL, WRITE, FREE = "--bf-vz-axis", "--bf-vz-2", "--bf-vz-1", "--bf-vz-4"
COLS = {"build": 172, "kernel": 312, "write": 452, "free": 612}
FULL = 100
ROWS = [
    # title, subtitle, then (threads sharing the job, or 0 for a job that is gone) per column
    ("Before 0.5.26", "one thread assembles", 10, 1, 1, 1),
    ("0.5.26", "a helper touches ahead", 10, 1, 1, 1),
    ("0.5.27", "four threads copy", 10, 4, 4, 1),
    ("0.5.31 and 0.5.32", "workers fill final place", 10, 10, 10, 1),
    ("0.5.33", "text spelled in place", 0, 10, 10, 1),
    ("Kept buffer", "research, on a VM", 0, 0, 10, 0),
]


def job(x, y, threads, colour, tip):
    """One job: a bar for each thread that shares it, or "gone"."""
    if not threads:
        return (
            f'<line x1="{x}" y1="{y + 17}" x2="{x + 16}" y2="{y + 17}" '
            f'style="stroke:var(--bf-muted);stroke-width:1.5"/>'
            f'<text class="bf-tm" x="{x + 23}" y="{y + 21}">gone</text>'
        )
    h = {1: 10, 4: 6, 10: 2.4}[threads]
    pitch = {1: 10, 4: 8, 10: 3.5}[threads]
    w = max(FULL / threads, 10)
    top = y + 17 - (pitch * threads) / 2
    bars = "".join(
        f'<rect x="{x}" y="{top + i * pitch:.1f}" width="{w:.0f}" height="{h}" rx="1.2" style="fill:var({colour})"/>'
        for i in range(threads)
    )
    return f"<g><title>{tip}</title>{bars}</g>"


def figure():
    """The whole <svg>, on one line."""
    b = []
    heads = (
        ("build", "Private buffer", "holds the text first", BUILD),
        ("kernel", "Fault and zero", "the kernel's part", KERNEL),
        ("write", "Write", "the result's bytes", WRITE),
        ("free", "Free", "", FREE),
    )
    for key, a, sub, colour in heads:
        x = COLS[key]
        b.append(f'<rect x="{x}" y="12" width="11" height="11" rx="2" style="fill:var({colour})"/>')
        b.append(f'<text class="bf-t-strong" x="{x + 17}" y="22">{a}</text>')
        b.append(f'<text class="bf-tm" x="{x}" y="40">{sub}</text>')
    b.append('<text class="bf-tm" x="612" y="40">after the call</text>')
    y = 54
    for title, sub, *threads in ROWS:
        b.append(
            f'<line x1="8" y1="{y}" x2="712" y2="{y}" style="stroke:var(--bf-vz-grid);stroke-width:1"/>'
        )
        b.append(f'<text class="bf-t-strong" x="8" y="{y + 25}">{title}</text>')
        b.append(f'<text class="bf-tm" x="8" y="{y + 42}">{sub}</text>')
        for (key, name, _, colour), n in zip(heads, threads):
            who = "one thread" if n == 1 else f"{n} threads"
            b.append(job(COLS[key], y + 11, n, colour, f"{title}: {name.lower()}, {who}"))
        y += 56
    b.append(
        f'<line x1="594" y1="8" x2="594" y2="{y}" style="stroke:var(--bf-muted);stroke-width:1.2;stroke-dasharray:4,4"/>'
    )
    aria = (
        "Six rows show who does each part of returning a fresh buffer. Before 0.5.26 one thread faults, zeroes "
        "and writes every page. In 0.5.26 a second thread takes the faults. In 0.5.27 four threads fault and "
        "write. In 0.5.31 and 0.5.32 up to ten workers do. In 0.5.33 the private buffer for the text goes "
        "too. Only a kept buffer removes the fault, the zeroing and the free."
    )
    return f'<svg viewBox="0 0 720 {y + 4}" role="img" aria-label="{aria}">{"".join(b)}</svg>'


if __name__ == "__main__":
    post = pathlib.Path(sys.argv[1])
    text, n = re.subn(
        r"(<!-- fig:who-pays -->\n)[^\n]*\n",
        lambda m: m[1] + figure() + "\n",
        post.read_text(encoding="utf-8"),
    )
    if n != 1:
        sys.exit("no single fig:who-pays marker")
    post.write_text(text, encoding="utf-8")
