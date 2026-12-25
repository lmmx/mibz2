"""Joins the recorded chapters into one voice track that fits the film.

    python3 tools/voice.py RECORDINGS OUT.wav            # the whole film
    python3 tools/voice.py RECORDINGS OUT.wav --only 4   # one chapter

RECORDINGS holds one file for each chapter, with the chapter's number as the first two digits after
"First-Return-". Each recording starts after a short lead, and gets the silences of silences.tsv, at times counted in it.
"""

import argparse
import json
import os
import subprocess
import wave
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
RATE = 48000
# Before the first recording, and before each of the others, whose chapters open with a title
LEAD = (0.6, 2.3)


def samples(path):
    """The recording as 16-bit mono."""
    return subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "s16le", "-ac", "1", "-ar", str(RATE), "-"],
                          check=True, capture_output=True).stdout


def silence(seconds):
    return bytes(2 * round(seconds * RATE))


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("recordings", type=Path)
    ask.add_argument("out", type=Path)
    ask.add_argument("--only", type=int)
    given = ask.parse_args()
    target = Path(os.environ.get("CARGO_TARGET_DIR", HERE / "target"))
    words = json.loads(subprocess.run([target / "release/words", "json"], check=True, capture_output=True).stdout)
    rows = [line.split("\t") for line in (HERE / "tools/silences.tsv").read_text().splitlines()[1:]]
    track = b""
    for k, chapter in enumerate(words["chapters"], 1):
        if given.only not in (None, k):
            continue
        found = list(given.recordings.glob(f"First-Return-{k:02d}*"))
        assert len(found) == 1, f"chapter {k}: {found}"
        voice, done, made = samples(found[0]), 0, silence(LEAD[k > 1])
        for at, added in sorted((float(r[1]), float(r[2])) for r in rows if int(r[0]) == k):
            cut = min(2 * round(at * RATE), len(voice))
            made += voice[done:cut] + silence(added)
            done = cut
        made += voice[done:]
        frames = round((chapter["end"] - chapter["start"]) * 30)
        room = 2 * frames * RATE // 30
        # Only silence may be cut off
        assert max(memoryview(made[room:]).cast("h"), default=0) < 400, f"chapter {k} is too long"
        track += made[:room] + bytes(max(0, room - len(made)))
    with wave.open(str(given.out), "wb") as f:
        f.setparams((1, 2, RATE, 0, "NONE", ""))
        f.writeframes(track)


if __name__ == "__main__":
    main()
