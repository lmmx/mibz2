"""Compare whole files with libbz2, and the damaged stream transcripts between arms."""
import bz2
import hashlib
import pathlib
import random
import shutil
import subprocess
import sys

root = pathlib.Path.cwd()
out = pathlib.Path(sys.argv[1]).resolve()
wikidata = root / 'corpora/wikidata.bz2'
assert hashlib.sha256(wikidata.read_bytes()).hexdigest() == (
    '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915')
x4 = out / 'wikidata-x4.bz2'
x4.write_bytes(wikidata.read_bytes()*4)
assert hashlib.sha256(x4.read_bytes()).hexdigest() == (
    '0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e')

a = root / 'research/composition-probes/a6b-aos6fp-ship-i9/corpora'
b = root / 'research/pooled-division/corpora'
files = [x4, wikidata, *(a / f'{n}.bz2' for n in ('text','pattern','runs')),
         *(b / f'{n}.bz2' for n in ('records','random'))]
# Separate, small multi-stream input with an empty stream and a periodic
# component. Damaged files can have an error after a delivered prefix.
rng = random.Random(33019)
d = b''.join(b'Q%d [item:%04d] "value" -> %02d\n' %
             (i, rng.randrange(256), i % 73) for i in range(8700))
sample = out / 'mixed.bz2'
sample.write_bytes(bz2.compress(d, 1) + bz2.compress(b'') +
                   bz2.compress((b'abcdefghijklmno' * 11111) + b'x' * 37777, 9))
files.append(sample)
for f in files:
    print(f.name,hashlib.sha256(f.read_bytes()).hexdigest(),flush=True)

for arm in ('control','candidate'):
    exe = out / f'verify-{arm}'
    with (out / f'whole-{arm}.tsv').open('w') as harness:
        harness.write('file\tthreads\tbytes\tblocks\tpool_fallback\n')
        harness.flush()
        for f in files:
            with subprocess.Popen([str(exe),'whole',str(f)],stdin=subprocess.PIPE,
                                  stdout=harness) as proc:
                with bz2.open(f, 'rb') as reader:
                    shutil.copyfileobj(reader,proc.stdin)
                proc.stdin.close()
                assert proc.wait() == 0, (arm, f)
    with (out / f'damage-{arm}.tsv').open('wb') as harness, (
        out / f'prefix-{arm}.bin'
    ).open('wb') as stream:
        subprocess.run([str(exe),'damage',str(sample)], check=True,
                       stdout=harness, stderr=stream)
    print(arm,'completed',flush=True)
for what in ('whole','damage'):
    control=(out/f'{what}-control.tsv').read_bytes()
    candidate=(out/f'{what}-candidate.tsv').read_bytes()
    if control!=candidate:
        subprocess.run(['diff','-u',out/f'{what}-control.tsv',out/f'{what}-candidate.tsv'],
                       check=True)
    print(what,len(control.splitlines())-int(what=='whole'),hashlib.sha256(control).hexdigest())
    if what=='damage':
        print('errors',control.count(b'Err('),'successes',control.count(b'Ok('))
left = (out / 'prefix-control.bin').read_bytes()
right = (out / 'prefix-candidate.bin').read_bytes()
assert left == right
assert len(left) == sum(int(row.split(b"\t")[2]) for row in control.splitlines())
print("prefix", len(left), hashlib.sha256(left).hexdigest())
