"""Exercise all four child arms on real output with disabled clocks."""

import bz2
import hashlib
from pathlib import Path
from types import SimpleNamespace

import pytest

import _lent
import child
import mibz2


@pytest.fixture
def modules():
    """Use the currently loaded CPython builds to test the child path and stamp checks."""
    source = Path(_lent.__file__).parent
    for module in (_lent, mibz2._mibz2, mibz2):
        Path(module.__file__).relative_to(source)
    return source


def test_child(modules, monkeypatch, tmp_path):
    """Exercise loader, digest, EOF verification and output counts outside any benchmark."""
    paths = [Path(m.__file__) for m in (_lent, mibz2._mibz2, mibz2)]
    digests = "".join(
        f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(modules)}\n" for p in paths
    )
    manifest = tmp_path / "modules.sha256"
    manifest.write_text(digests)
    original = Path.read_text

    def local_manifest(path, **kwargs):
        return original(manifest if path.name == manifest.name else path, **kwargs)

    monkeypatch.setattr(Path, "read_text", local_manifest)
    monkeypatch.setattr(
        child, "time", SimpleNamespace(perf_counter_ns=lambda: 0, process_time_ns=lambda: 0)
    )
    data = b"reversible" * 90
    f = tmp_path / "smoke.bz2"
    f.write_bytes(bz2.compress(data))
    monkeypatch.setitem(child.SIZES, f.stem, len(data))
    h = _lent.Digest()
    h.update(data)
    for arm in ("py-blocks", "py-file", "py-decompress", "py-exact"):
        report = child.sample(modules, arm, 1, f)
        assert report["hash"] == h.finish() and report["out"] == len(data)
        assert ("last_byte_s" in report) is (arm in {"py-blocks", "py-file"})
        assert ("api_s" in report) is (arm in {"py-exact", "py-decompress"})
    manifest.write_text("0" * 64 + "  _lent.abi3.so\n")
    with pytest.raises(ValueError, match="changed module"):
        child.load(modules)
