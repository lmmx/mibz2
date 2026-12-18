"""Periodic blocks at the same data scale as the training corpus."""
import bz2
from fixtures import path, ref


def make():
    sample = ref("train")[0].read_bytes()
    for n in [400000, 435000, 446000]:
        label = f"cycle-{n}"
        text = sample[:n] * 2
        compressed = bz2.compress(text)
        assert bz2.decompress(compressed) == text
        path(label).write_bytes(compressed)
        ref(label)[0].write_bytes(text)


if __name__ == "__main__":
    make()
