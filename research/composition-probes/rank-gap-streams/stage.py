"""Export exactly the split worker source and add the isolated research entry points."""
import argparse
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = '6efb039ecb2ed8d5ecc57b51a078aac3f16a36de'
FEATURES = 'par-fused,worker-kernel-stack,split-flatq'


def cut(s, start, end):
    i = s.index(start)
    return s[i:s.index(end, i)]


def once(s, old, new):
    assert s.count(old) == 1, (s.count(old), old[:80])
    return s.replace(old, new)


def export(work):
    if work == ROOT or ROOT in work.parents:
        raise ValueError('Use a disposable directory outside the repository')
    marker = work / '.rank-gap-export'
    if work.exists() and any(work.iterdir()) and not marker.exists():
        raise ValueError('Refusing to overlay an existing directory')
    work.mkdir(exist_ok=True, parents=True)
    marker.write_text(PIN)
    archive = subprocess.check_output(['git', 'archive', PIN, 'Cargo.toml', 'Cargo.lock',
                                       'README.md', 'src', 'examples', 'tests', 'benches'],
                                      cwd=ROOT)
    subprocess.run(['tar', '-x', '-C', work], input=archive, check=True)
    (work / 'src/bin').mkdir(exist_ok=True)
    return work / 'src'


def read(name):
    return (HERE / name).read_text()


def stage(work, mode):
    src = export(work)
    split = src / 'runs/split16.rs'
    osf = src / 'open/endpoint/out_scratch_flat.rs'
    openrs = src / 'open.rs'
    lib = src / 'lib.rs'
    front, arena, op, api = (p.read_text() for p in [split, osf, openrs, lib])
    # Access the same raw three words already supplied by the AVX2 front.
    front = once(front, 'struct RawStrip {', 'pub(crate) struct RawStrip {')
    for field in ['from: u32,', 'thin_before: u32,', 'wb: u32,',
                  'raw_strips: Vec<RawStrip>,']:
        front = once(front, f'\n    {field}\n', f'\n    pub(crate) {field}\n')
    front += '\n' + read('finish.rs')
    arena += '\n' + read('arena.rs')
    if mode == 'micro':
        # Extract the exact control loops so the calibration includes the
        # V6b assertions, layouts, staging and image-order gather.
        final = cut(front, '    // ---- Post-loop O(strips)', '\n}\n')
        final = once(final, '    let p = b.orig_ptr;', '')
        front += '''
pub(crate) fn finish_control(sr: &mut SplitRuns, mut thin_cnt: [u32; 256],
                            n: usize, p: u32) -> Option<(usize, usize)> {
    let n_thin_recs = sr.thin_runs.len();
    let n_raw_strips = sr.raw_strips.len();
''' + final + '\n}\n'
        s = op[op.index('    pub(crate) fn try_run_split_with_settle('):]
        stage_ctrl = cut(s, '            let all = ', '            self.bands.clear();')
        stage_rank = cut(stage_ctrl, '            let need = ', '            self.tiles.clear();')
        s = arena[arena.index('    fn induced_out_scratch_flat_with<L: Links>'): ]
        construct = cut(s, '        let tape = FlatSlice::create', '        let (mut remaining')
        arena += read('micro.rs').replace('// CONTROL_INDEX', stage_ctrl).replace(
            '// RANK_SIZE', stage_rank).replace('// CONTROL_BUILD', construct)
        op = once(op, 'mod endpoint;', 'pub(crate) mod endpoint;')
        endpoint = src / 'open/endpoint.rs'
        endpoint.write_text(once(endpoint.read_text(), 'mod out_scratch_flat;',
                                 'pub(crate) mod out_scratch_flat;'))
        api += '\npub use open::endpoint::out_scratch_flat::RankBench;\n'
        (src / 'bin/columns.rs').write_text(read('columns.rs'))
        (src / 'bin/rank_micro.rs').write_text(read('rank_micro.rs'))
    elif mode == 'worker':
        import sys
        sys.dont_write_bytecode = True
        from overlay import combined
        front, arena, op, api = combined(front, arena, op, api)
        (src / 'bin/rank_worker.rs').write_text(read('rank_worker.rs'))
    else:
        raise ValueError(mode)
    for p, s in [(split, front), (osf, arena), (openrs, op), (lib, api)]:
        p.write_text(s)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('work', type=Path)
    parser.add_argument('mode', choices=['micro', 'worker'])
    args = parser.parse_args()
    stage(args.work.resolve(), args.mode)
