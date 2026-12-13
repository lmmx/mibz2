"""perf script Python callback: reuses #3018 perf_scope with exact CPU and event-base checks."""

import os
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "t116-i9-counter-qualification"))
import perf_scope


def normalize_event_base(name):
    text = name.strip()
    m = re.match(r"^(?:default_core|cpu)/([^/]+)/.*$", text, re.I)
    if m:
        text = m.group(1)
    return text.split(":", 1)[0].strip().lower()


def process_event(event):
    if event["sample"]["cpu"] != int(os.environ["T116_CPU"]):
        raise ValueError(f"recording contains wrong CPU: {event['sample']['cpu']}")
    if normalize_event_base(event["ev_name"]) != os.environ["T116_EVENT_BASE"]:
        raise ValueError(f"recording contains wrong event: {event['ev_name']}")
    perf_scope.process_event(event)


def trace_end():
    perf_scope.trace_end()
