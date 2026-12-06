"""Bounded deterministic differential checks; stdout is the result record."""
import hashlib
import itertools
import json
from pathlib import Path
import random
import resource
import subprocess
import time

from summary import IDLE, chunk_seeds, compose, emit, finished, power, summarize


def dense(word, state):
    # Independent state-table oracle: no summary code or step() is used.
    previous, run = state
    size = 0
    for byte in word:
        if run == 4:
            size += byte
            previous, run = -1, 0
        elif byte == previous:
            size += 1
            run += 1
        else:
            size += 1
            previous, run = byte, 1
    return (previous, run), size


def scalar(word):
    # Independent group parser, mirroring src/rle.rs's valid output/error rule.
    output = bytearray()
    i = 0
    while i < len(word):
        byte = word[i]
        if word[i:i + 4] == bytes([byte]) * 4:
            if i + 4 == len(word):
                return False, None
            output.extend(bytes([byte]) * (4 + word[i + 4]))
            i += 5
        else:
            output.append(byte)
            i += 1
    return True, bytes(output)


def main():
    start = time.process_time()
    counts = dict(words=0, state_checks=0, split_checks=0, scalar_checks=0,
                  associativity_checks=0, seeded_chunks=0, invalid_rejections=0)
    reduced_states = [IDLE] + [(b, r) for b in (0, 1, 2, 255) for r in range(1, 5)]
    cache = {}
    for length in range(9):
        for values in itertools.product((0, 1), repeat=length):
            word = bytes(values)
            summary = summarize(word)
            cache[word] = summary
            counts['words'] += 1
            for state in reduced_states:
                assert summary.apply(state) == dense(word, state)
                counts['state_checks'] += 1
            state, out = emit(word)
            good, expected = scalar(word)
            assert finished(state) == good
            if good:
                assert out == expected
            counts['scalar_checks'] += 1
            for cut in range(length + 1):
                assert compose(cache[word[:cut]], cache[word[cut:]]) == summary
                counts['split_checks'] += 1
            for a in range(length + 1):
                for b in range(a, length + 1):
                    x, y, z = cache[word[:a]], cache[word[a:b]], cache[word[b:]]
                    assert compose(compose(x, y), z) == compose(x, compose(y, z)) == summary
                    counts['associativity_checks'] += 1
    full_states = [IDLE] + [(b, r) for b in range(256) for r in range(1, 5)]
    fixtures = [b'', bytes(range(256)), bytes(reversed(range(256)))]
    for byte in range(256):
        fixtures.extend([bytes([byte]), bytes([byte]) * 4,
                         bytes([byte]) * 4 + b'\xff', bytes([byte]) * 5 + b'\0'])
    for word in fixtures:
        state, emitted = emit(word)
        good, expected = scalar(word)
        assert finished(state) == good
        if good:
            assert emitted == expected
        counts['scalar_checks'] += 1
        summary = summarize(word)
        for state in full_states:
            assert summary.apply(state) == dense(word, state)
            counts['state_checks'] += 1
    rng = random.Random(20261202)
    for _ in range(1000):
        # Mix raw words, deliberate long runs/counts, and empty chunks.
        chunks = []
        for _ in range(rng.randrange(1, 12)):
            byte = rng.randrange(256)
            chunks.append(bytes([byte]) * rng.randrange(9) if rng.randrange(2)
                          else bytes(rng.randrange(256) for _ in range(rng.randrange(20))))
        summaries = list(map(summarize, chunks))
        incoming = rng.choice(full_states)
        seeds, final, total = chunk_seeds(summaries, incoming)
        assembled = bytearray(total)
        folded = summarize(b'')
        for chunk, summary, (state, offset) in zip(chunks, summaries, seeds):
            end, output = emit(chunk, state)
            assert (end, len(output)) == summary.apply(state)
            assembled[offset:offset + len(output)] = output
            folded = compose(folded, summary)
            counts['seeded_chunks'] += 1
        state, expected = emit(b''.join(chunks), incoming)
        assert (final, total) == (state, len(expected)) == folded.apply(incoming)
        assert assembled == expected
        prefix = b'' if incoming == IDLE else bytes([incoming[0]]) * incoming[1]
        good, independently_parsed = scalar(prefix + b''.join(chunks))
        assert good == finished(final)
        if good:
            assert assembled == independently_parsed[len(prefix):]
        counts['scalar_checks'] += 1
        assert folded == summarize(b''.join(chunks))
    # No fixed-length same-byte prefix synchronizes the five phases.
    for length in range(1, 101):
        summary = summarize(bytes(length))
        states = [IDLE] + [(0, r) for r in range(1, 5)]
        assert len({summary.apply(s)[0] for s in states}) == 5
    # Length alone is context-dependent; pending count byte changes even its size.
    assert summarize(b'\xff').apply(IDLE)[1] == 1
    assert summarize(b'\xff').apply((65, 4))[1] == 255
    chunks = [b'AAA', b'A\x02']
    seeds, end, total = chunk_seeds(list(map(summarize, chunks)))
    assert seeds == [(IDLE, 0), ((65, 3), 3)] and end == IDLE and total == 6
    assert emit(b''.join(chunks))[1] == b'A' * 6
    for bad in [(-1, 1), (0, 0), (256, 1), (0, 5), (True, 1), (0, True), None, [0, 1]]:
        try:
            summarize(b'a').apply(bad)
        except ValueError:
            counts['invalid_rejections'] += 1
        else:
            raise AssertionError(bad)
    for bad in ['x', [1], bytearray(b'a')]:
        try:
            summarize(bad)
        except ValueError:
            counts['invalid_rejections'] += 1
        else:
            raise AssertionError(bad)
    counts['power_checks'] = 0
    for word, summary in cache.items():
        if len(word) <= 5:
            for repetitions in range(17):
                repeated = power(summary, repetitions)
                for state in reduced_states:
                    assert repeated.apply(state) == dense(word * repetitions, state)
                    counts['power_checks'] += 1
    huge_repetitions = 2 ** 80
    huge = power(summarize(bytes(5)), huge_repetitions)
    assert huge.apply() == (IDLE, 4 * huge_repetitions)
    for bad in [-1, True, 1.5]:
        try:
            power(summarize(b'a'), bad)
        except ValueError:
            counts['invalid_rejections'] += 1
        else:
            raise AssertionError(bad)
    elapsed = time.process_time() - start
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    assert elapsed <= 180 and rss <= 256 * 1024
    root = Path(__file__).parent
    print(json.dumps(dict(
        counts=counts, failures=0, seed=20261202,
        full_byte_fixtures=len(fixtures), all_state_count=len(full_states),
        nonsynchronizing_lengths=100, cpu_seconds=elapsed, max_rss_kib=rss,
        huge_repetitions=huge_repetitions, huge_decoded_length=huge.apply()[1],
        source_commit=subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip(),
        sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in (root / 'summary.py', root / 'check.py')},
        split_example=dict(encoded=[65, 65, 65, 65, 2], decoded=[65] * 6,
                           chunk_offsets=[0, 3], decoded_length=6),
    ), indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
