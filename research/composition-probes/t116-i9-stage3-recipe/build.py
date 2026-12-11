"""Rebuild the screened T116 decoder from its original Git objects."""

import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
JOURNAL = ROOT / 'docs/journal/2026-12-08-routing-and-spelling'
LANES = JOURNAL / 'open_walk_skip/rust_lanes'
SCREEN = json.loads((HERE / 'screen.json').read_text())
TOOLCHAIN = '1.99.1-x86_64-unknown-linux-gnu'


def sha(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def output(*args, **kwargs):
    return subprocess.check_output(list(args), **kwargs)


def source_files(directory):
    """Recover each input at the registered content hash, using the local cache first."""
    paths = []
    for entry in SCREEN['inputs']:
        name = 'windows/wikidata-20261019/' + entry['name'] + '.bin'
        p = ROOT / name
        if not p.exists():
            p = directory / Path(name).name
            p.write_bytes(output('git', 'show', SCREEN['input_branch'] + ':' + name))
        if sha(p) != entry['sha256']:
            raise ValueError(f'wrong input {p}')
        paths.append(p)
    return paths


def build(width, scratch, files, out):
    arm = SCREEN['arms'][f'k{width}']
    dest = scratch / f'k{width}'
    dest.mkdir()
    source = SCREEN['source']
    archive = output('git', 'archive', source, 'Cargo.toml', 'Cargo.lock', 'README.md',
                     'src', 'examples', 'tests', 'benches')
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(dest, filter='data')
    if width != 4:
        subprocess.run(['patch', '-p1', '-i', LANES / f'k{width}_macro.patch'],
                       check=True, cwd=dest, stdout=subprocess.DEVNULL)
    driver = dest / 'examples/tie_driver.rs'
    driver.write_bytes((JOURNAL / 'endpoint_tie_replace/tie_driver.rs').read_bytes())
    verifier = dest / 'examples/t116_verify.rs'
    verifier.write_bytes((ROOT / 'research/permutation-constructor-probes/endpoint-packed-tie/'
                           'endpoint_direct_tie.rs').read_bytes())
    for path, key in [(driver, 'driver'), (verifier, 'verify_driver'),
                      (dest / 'src/open/lanes.rs', 'lane_source')]:
        if sha(path) != arm[key + '_sha256']:
            raise ValueError(f'wrong {key} for width {width}')

    env = dict(os.environ, RUSTUP_TOOLCHAIN=TOOLCHAIN, LC_ALL='C')
    for key in list(env):
        if (key in {'FORCED', 'RUSTFLAGS', 'RUSTC', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER',
                    'CARGO_ENCODED_RUSTFLAGS', 'CARGO_TARGET_DIR', 'CARGO_BUILD_TARGET_DIR'}
                or key.startswith(('CARGO_PROFILE_', 'CARGO_TARGET_', 'CARGO_BUILD_'))):
            del env[key]
    for args, key in [(('rustc', '-vV'), 'rustc'), (('cargo', '-V'), 'cargo')]:
        if output(*args, cwd=dest, env=env, text=True) != SCREEN[key]:
            raise ValueError(f'wrong {key}')
    with (out / f'build-{width}.log').open('w') as log:
        subprocess.run(['cargo', 'build', '--locked', '--release', '--target-dir', 'target',
                        '--example', 'tie_driver', '--example', 't116_verify', '-vv'],
                       check=True, cwd=dest, env=env, stdout=log, stderr=subprocess.STDOUT)
    binaries = dest / 'target/release/examples'
    verify = output(binaries / 't116_verify', '1', *files, env=dict(env, VERIFY_PLAIN='1'),
                    stderr=subprocess.STDOUT, text=True)
    (out / f'parity-{width}.txt').write_text(verify)
    if ('verified 431 blocks 209700196 bytes against Plain; FNV1a 7e03818a3b10adaa' not in verify
            or 'blocks 431 bytes 209700196 fold ea01be46014b9a05' not in verify):
        raise ValueError(f'failed Plain/CRC parity for width {width}')
    binary = binaries / 'tie_driver'
    identity = {'sha256': sha(binary), 'elf': output('readelf', '-n', binary, text=True)}
    (out / f'binary-{width}.json').write_text(json.dumps(identity))
    return binary
