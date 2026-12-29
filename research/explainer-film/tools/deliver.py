"""Make everything that is handed over, from the compiled film.

    python3 tools/deliver.py OUT              # film, chapters, stills, poster, preview card
    python3 tools/deliver.py OUT --master M   # the same, from a master rendered earlier
    python3 tools/deliver.py OUT --stills     # only the still pictures
    python3 tools/deliver.py OUT --page --master M   # only page.mp4, the small copy for the documentation page

fframes draws and encodes every frame (`film render`). ffmpeg then makes one smaller encode of that master, with a
key frame at the start of each chapter, and copies the chapters out of it without encoding again.

    python3 tools/deliver.py OUT --master M --voice V   # with a recording of narration.srt

The recording starts with the film. It is raised to the loudness that video sites expect, and each chapter gets its part.
The videos and the recording are not kept in git.
"""

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent
# From -24 LUFS to about -16, with the peaks held below full scale
LOUDER = "volume=8dB,alimiter=limit=0.84:level=false,apad"
AAC = ["-c:a", "aac", "-b:a", "160k", "-ar", "48000"]
# GitHub takes videos of up to 10 MB in a comment
MOST = 9_900_000
COLOURS = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"
BT709 = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]


def programs():
    target = Path(os.environ.get("CARGO_TARGET_DIR", CRATE / "target")) / "release"
    return target / "film", target / "words"


def run(*command, **more):
    return subprocess.run([str(c) for c in command], check=True, **more)


def ffmpeg(*command):
    run("ffmpeg", "-hide_banner", "-loglevel", "error", "-y", *command)


def slug(name):
    return re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")


def seconds(path):
    shown = ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=nb_frames", "-of", "csv=p=0"]
    return int(run(*shown, path, capture_output=True, text=True).stdout) / 30


def film_and_chapters(master, out, words, voice):
    chapters = json.loads(run(words, "json", capture_output=True, text=True).stdout)["chapters"]
    for c in chapters:
        # The list is rounded to hundredths of a second; every chapter starts on a frame
        c["start"], c["end"] = round(c["start"] * 30) / 30, round(c["end"] * 30) / 30
    marks = out / "chapters.ffmetadata"
    marks.write_text(run(words, "chapters", capture_output=True, text=True).stdout)
    # Two scenes may share a chapter name in a file name, so the number comes first
    starts = ",".join(f"{max(0, c['start'] - 0.01):.3f}" for c in chapters)
    film = out / "film.mp4"
    ffmpeg("-i", master, "-i", marks, "-map", "0:v:0", "-map_metadata", "1", "-map_chapters", "1",
           "-vf", COLOURS, *BT709,
           "-c:v", "libx264", "-preset", "medium", "-tune", "animation", "-crf", "20", "-g", "150",
           "-force_key_frames", starts, "-movflags", "+faststart", film)
    marks.unlink()
    if voice:
        silent = film.rename(out / "silent.mp4")
        ffmpeg("-i", silent, "-i", voice, "-map", "0", "-map", "1:a:0", "-map_chapters", "0", "-c:v", "copy", "-af", LOUDER, *AAC,
               "-t", f"{seconds(silent):.3f}", "-movflags", "+faststart", film)
        silent.unlink()
    folder = out / "chapters"
    folder.mkdir(exist_ok=True)
    total = 0.0
    for k, c in enumerate(chapters, 1):
        part = folder / f"{k:02}-{slug(c['name'])}.mp4"
        length = c["end"] - c["start"]
        frames = round(length * 30)
        # Counted in frames: cut by time, a copy also takes the first frames of the next chapter, which are stored early
        start = ["-ss", f"{c['start']:.6f}"]
        sound = [*start, "-i", voice, "-map", "1:a:0", "-af", LOUDER, *AAC, "-t", f"{length:.3f}"] if voice else []
        ffmpeg(*start, "-i", film, *sound, "-frames:v", frames, "-map", "0:v:0", "-c:v", "copy",
               "-map_chapters", "-1", "-metadata", f"title={c['name']}", "-movflags", "+faststart", part)
        if part.stat().st_size > MOST:
            again = [*start, "-i", master, *sound, "-frames:v", frames, "-map", "0:v:0", "-vf", COLOURS, *BT709]
            ffmpeg(*again, "-c:v", "libx264", "-preset", "slow", "-tune", "animation", "-crf", "24", "-g", "300",
                   "-map_chapters", "-1", "-metadata", f"title={c['name']}", "-movflags", "+faststart", part)
        if part.stat().st_size > MOST:
            sys.exit(f"{part.name} is larger than {MOST} bytes")
        found = seconds(part)
        if abs(found - length) > 1e-3:
            sys.exit(f"{part.name} is {found:.3f} s long, not {length:.3f}")
        total += found
    if abs(total - seconds(film)) > 1e-3:
        sys.exit(f"the chapters add up to {total:.3f} s, the film is {seconds(film):.3f} s")


def page_copy(master, out, words, voice):
    """A 1280 x 720 copy, small enough to keep in the repository: docs/site/assets/film/film.mp4."""
    marks = out / "chapters.ffmetadata"
    marks.write_text(run(words, "chapters", capture_output=True, text=True).stdout)
    sound = ["-i", voice, "-map", "2:a:0", "-af", LOUDER, "-c:a", "aac", "-b:a", "48k", "-ac", "1", "-ar", "48000",
             "-t", f"{seconds(master):.3f}"] if voice else []
    ffmpeg("-i", master, "-i", marks, *sound, "-map", "0:v:0", "-map_metadata", "1", "-map_chapters", "1",
           "-vf", "scale=1280:720:flags=lanczos:out_color_matrix=bt709:out_range=tv,format=yuv420p", *BT709,
           "-c:v", "libx264", "-preset", "medium", "-tune", "animation", "-crf", "34", "-g", "300",
           "-movflags", "+faststart", out / "page.mp4")
    marks.unlink()


def stills(film, out):
    folder = out / "stills"
    folder.mkdir(exist_ok=True)
    shots = json.loads((HERE / "stills.json").read_text())
    for s in shots:
        spare = folder / "spare"
        crop = ["--crop", s["crop"], "--zoom", "1"] if "crop" in s else []
        run(film, "frame", s["at"], *crop, "-o", spare, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        made = list(spare.glob("*.png"))
        if len(made) != 1:
            sys.exit(f"{s['name']}: expected one picture at {s['at']}, found {len(made)}")
        if s.get("card"):
            # What a link to the page shows: 1200 x 630, without the frame's empty edges
            ffmpeg("-i", made[0], "-vf", "scale=1200:675:flags=lanczos,crop=1200:630:0:18", folder / f"{s['name']}.png")
            made[0].unlink()
        else:
            ffmpeg("-i", made[0], "-c:v", "libwebp", "-lossless", "1", "-compression_level", "6", folder / f"{s['name']}.webp")
            made[0].rename(folder / f"{s['name']}.png")
        spare.rmdir()


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("out", type=Path)
    ask.add_argument("--master", type=Path, help="a full render made earlier; otherwise it is made now")
    ask.add_argument("--voice", type=Path, help="a recording of narration.srt; without it the videos are silent")
    ask.add_argument("--stills", action="store_true", help="only the still pictures")
    ask.add_argument("--page", action="store_true", help="only the small copy for the documentation page")
    given = ask.parse_args()
    given.out.mkdir(parents=True, exist_ok=True)
    film, words = programs()
    if not given.page and not given.voice:
        stills(film, given.out)
    if given.stills:
        return
    master = given.master
    if master is None:
        master = given.out / "master.mp4"
        run(film, "render", "-o", master)
    if given.page:
        return page_copy(master, given.out, words, given.voice)
    film_and_chapters(master, given.out, words, given.voice)


if __name__ == "__main__":
    main()
