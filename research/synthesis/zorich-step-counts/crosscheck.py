"""Cross-check zorich.zorich against the 18:25Z journal counter (zorich_phase_count_check.right_end), which runs
elementary right-end Rauzy moves on fixed-coordinate band geometry: identical (steps, phases, ties) on every
single-cycle column (binary <= 12, ternary <= 8, quaternary <= 7) and on the journal's eight named inputs."""
import contextlib, io, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
J = os.path.join(HERE, '../../../docs/journal/2026-12-08-routing-and-spelling')
sys.path.insert(0, J); sys.path.insert(0, HERE)
from zorich import zorich
from rauzy_lane_packet_check import geometry
from rauzy_pieces import single_cycle_columns
with contextlib.redirect_stdout(io.StringIO()):
    import zorich_phase_count_check as Z

def conv(b):
    return ({i: b[i].width for i in b}, sorted(b, key=lambda i: b[i].top), sorted(b, key=lambda i: b[i].bottom))

k = 0
for col, b in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
    s = zorich(*conv(b))
    assert Z.right_end(dict(b)) == (s['elementary'], s['phases'], s['ties']), col
    k += 1
for name, col in Z.cases.items():
    b = geometry(col)
    s = zorich(*conv(b))
    assert Z.right_end(dict(b)) == (s['elementary'], s['phases'], s['ties']), name
print(f'{k} single-cycle columns and {len(Z.cases)} named inputs: identical (steps, phases, ties)')
