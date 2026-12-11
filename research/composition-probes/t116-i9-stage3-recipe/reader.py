"""perf Python interface: identical #3018 attribution, additionally check CPU and event."""

import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 't116-i9-counter-qualification'))
import perf_scope


def process_event(event):
    if event['sample']['cpu'] != int(os.environ['T116_CPU']) or event['ev_name'] != os.environ['T116_EVENT']:
        raise ValueError('recording contains a different CPU or event')
    perf_scope.process_event(event)


def trace_end():
    perf_scope.trace_end()
