"""Compare no-skip source-control event sequence with independently audited interpreter."""
import importlib.util
import json
import subprocess
import tempfile
from pathlib import Path

pin = '5a7c20e08291c841c4d0517cf387470d652d804c'
path = 'research/synthesis/open-edge-trace-review/check.py'
source = subprocess.check_output(['git', 'show', f'{pin}:{path}'], text=True)
here = Path(__file__).parent
with tempfile.TemporaryDirectory() as directory:
    temporary = Path(directory)
    module_path = temporary / 'a/b/c/control.py'
    module_path.parent.mkdir(parents=True)
    module_path.write_text(source)
    spec = importlib.util.spec_from_file_location('independent_control', module_path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    subprocess.run(['g++', '-O2', '-std=c++17', '-Wall', '-Wextra', '-Werror', '-I',
                    'docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar',
                    str(here / 'trace.cpp'), '-o', str(temporary / 'trace')], check=True)
    cases = reads = emits = 0
    for name, rows, mark in module.fixtures():
        edges = module.cycle(rows)
        stdin = ' '.join(map(str, [len(edges), mark, *edges]))
        actual = subprocess.check_output([str(temporary / 'trace')], input=stdin, text=True)
        actual = [(kind, int(row)) for kind, row in (line.split() for line in actual.splitlines())]
        expected = [('e' if kind == 'emit' else 'r', row) for kind, row, segment in module.control(edges, mark)]
        assert actual == expected, name
        cases += 1
        reads += sum(kind == 'r' for kind, row in actual)
        emits += sum(kind == 'e' for kind, row in actual)
    print(json.dumps({'interpreter_pin': pin, 'cases': cases, 'reads_including_tags': reads,
                      'emits': emits, 'event_sequences_match': True}, indent=2))
