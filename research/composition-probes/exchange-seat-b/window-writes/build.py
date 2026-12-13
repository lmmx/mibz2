"""Build the small placement harness in a caller-supplied temporary directory."""
import os
from pathlib import Path
import subprocess
import sys

here = Path(__file__).resolve().parent
repo = here.parents[3]
work = Path(sys.argv[1]).resolve()
base = repo / 'docs/journal/2026-12-08-routing-and-spelling'
subprocess.run([sys.executable, base / 'allsup_symmetry/reread/prepare.py', work], check=True)
control = here.parents[1] / 'exchange-seat-a/placement-check/wire_timed.cpp'
source = control.read_text()
(work / 'controls.hpp').write_text(source[:source.index('// Four lanes from anchors')])
subprocess.run([
    os.environ.get('CXX', 'g++'), '-std=c++17', '-O3', '-march=x86-64-v3',
    '-I', work, '-I', here.parent / 'wired-rulers',
    '-I', base / 'bwt_surface_and_output_cuts/grammar', here / 'measure.cpp',
    '-o', work / 'measure',
], check=True)
