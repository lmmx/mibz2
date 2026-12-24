"""Lossless storage of the per-block CSVs and timing logs. No executable payloads."""
import gzip
import hashlib
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent
INDEX = ROOT / 'RECORDS.tsv'
ARCHIVE = ROOT / 'records.gz'


def safe(name):
    p = ROOT / name
    if (not name or p.relative_to(ROOT).as_posix() != name or p.resolve() != p or
            p.suffix not in ('.csv', '.log') or '..' in p.parts):
        raise ValueError(name)
    return p


def digest(data):
    return hashlib.sha256(data).hexdigest()


def pack(names):
    # Make the stream reproducible for fixed zlib. No timestamps or host paths.
    with INDEX.open('x') as index, ARCHIVE.open('xb') as f:
        print('sha256', 'bytes', 'path', sep='\t', file=index)
        with gzip.GzipFile(filename='', mode='wb', fileobj=f, mtime=0) as stream:
            for name in sorted(names):
                data = safe(name).read_bytes()
                print(digest(data), len(data), name, sep='\t', file=index)
                stream.write(data)


def read(restore):
    seen = set()
    with ARCHIVE.open('rb') as f, gzip.GzipFile(fileobj=f) as stream:
        for line in INDEX.read_text().splitlines()[1:]:
            sha, size, name = line.split('\t')
            p = safe(name)
            size = int(size)
            if size < 0 or name in seen:
                raise ValueError(name)
            data = stream.read(size)
            if len(data) != size or digest(data) != sha:
                raise ValueError('integrity failure: ' + name)
            if p.exists():
                if data != p.read_bytes():
                    raise ValueError('local record differs: ' + name)
            elif restore:
                p.parent.mkdir(exist_ok=True, parents=True)
                with p.open('xb') as target:
                    target.write(data)
            seen.add(name)
        if stream.read(1) or not seen:
            raise ValueError('incorrect archive length')
    print(len(seen), 'records verified')


if __name__ == '__main__':
    if sys.argv[1:] == ['pack']:
        pack(sys.stdin.read().splitlines())
    elif sys.argv[1:] not in (['verify'], ['restore']):
        raise SystemExit('usage: python3 records.py verify|restore|pack')
    read(sys.argv[1:] == ['restore'])
