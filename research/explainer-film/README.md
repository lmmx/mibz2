# First return: how mibz2 undoes bzip2

A narrated, twenty-one-minute animated film, in seventeen chapters, of the mibz2 decoder, version 0.5.36: how bzip2 arranges a text, how an ordinary
decoder walks it back, how mibz2 finds the same walk in far fewer steps, and why its three ways to call it differ in speed.

Every frame is computed from the recorded traces in `fixtures/` and the time. There is no video editing: the crate *is*
the film, drawn with [fframes](https://fframes.studio) on the CPU. It is a workspace of its own, so nothing in mibz2
builds it or depends on it.

| | |
|---|---|
| [`STORYBOARD.md`](STORYBOARD.md) | the picture language, and what happens in every scene |
| [`SCRIPT.md`](SCRIPT.md) | the narration beside the captions: every line's start, to the frame, how long it is spoken, and the silence after it |
| [`narration.srt`](narration.srt) | the narrator's lines alone, as subtitles, to record a voice against |
| [`NARRATION-THIRD-CUT.md`](NARRATION-THIRD-CUT.md) | the narration as it was written, with what each pause is for: of the third cut, and of the present one |
| [`NARRATION-REWRITE.md`](NARRATION-REWRITE.md) | history: what was wrong with the first narration, the second draft, and a journal of decisions |
| [`EVIDENCE.md`](EVIDENCE.md) | the release shown, what is illustrative, where the benchmarks come from, and where the picture simplifies |
| [`FIGURES.md`](FIGURES.md) | every number on screen, and its source |
| [`trace/SCHEMA.md`](trace/SCHEMA.md) | the traces: fields, conventions, checks |
| `trace/` | the Python that writes and checks them; it uses only the standard library |
| `src/kit/` | the shared parts: rails, ribbons, the exchange, the text line, captions, the pictures scenes hand over |
| [`narration-voice.txt`](narration-voice.txt) | the narration as it is given to the voice: whole paragraphs, no times |
| `src/cut.rs` | the edit: each line of the narration, the silence after it, the caption, and which stretch of a scene is shown |
| `tools/silences.tsv` | where the cut adds silence to the recordings, and how much |
| `src/left_out.tsv` | figures that the scenes can draw and the cut leaves out |
| `src/scenes/` | one file for each scene, drawn on its own clock |
| `src/bin/scenes.rs` | the same commands as `film`, for one scene on its own clock |
| `player/` | the same film as a WebAssembly player for the browser (optional) |

## Build

    cargo build --release                       # some minutes the first time, then seconds

`rust-toolchain.toml` at the top of the repository selects a compiler that is new enough (1.99.1). On Debian or Ubuntu
the renderer also needs

    sudo apt-get install -y clang libclang-dev yasm nasm ninja-build libx264-dev libx265-dev libopus-dev \
        libvpx-dev libasound2-dev libmp3lame-dev libfontconfig1-dev

fframes brings a compiled FFmpeg that expects **x264 build 163**, the one in Ubuntu 22.04. With a newer x264 the linker
stops at `x264_encoder_open_163`. Then unpack 22.04's `libx264-163` package into a folder, add a link `libx264.so`, and
point both `LIBRARY_PATH` and `LD_LIBRARY_PATH` at it. No GPU is used.

## Look at it

    film=target/release/film
    $film timeline                              # the scenes and their frames
    $film frame Joining@14s Save@30s -o shots      # single frames
    $film strip Joining                           # a contact sheet
    $film inspect Joining --pops                  # anything that jumps between two frames
    $film render Joining --draft -o joins.mp4     # one scene, small and quick
    $film render -o film.mp4                    # all of it

A scene is one file. Change it, build, look at single frames.

## Check

    python3 trace/check_fixtures.py             # the traces against libbz2, brute force and each other
    python3 trace/make_bench.py --check         # the benchmark figures against the raw runs they come from
    cargo test --release                        # reads the pictures: every number has a source, captions can be read,
                                                # and the film's replays end where the traces do

`make_bench.py` reads the repository's `evidence` branch (`git fetch origin evidence`). `trace/make_fixtures.py` writes the
traces again. For the genuine block it needs the benchmark corpus: `bash bench/corpus.sh`, at the top of the repository,
builds `corpora/wikidata.bz2`; give that path to both scripts with `--corpus`.

## Deliver

    python3 tools/deliver.py OUT                # the film, its chapters, the stills and the poster
    python3 tools/voice.py RECORDINGS V         # one voice track from a recording of each chapter
    python3 tools/deliver.py OUT --master M --voice V   # film and chapters with that voice track

writes `film.mp4` with chapter markers, one MP4 for each chapter, and the still pictures named in `tools/stills.json`.
With `--page` it writes only `page.mp4`, the 1280 × 720 copy that the documentation page plays, with the voice track if one is
given. `tools/page.py` writes that page's chapter list, transcript and subtitles.
It needs `ffmpeg` for the last step only: fframes renders the whole film, and ffmpeg makes the smaller file and cuts it
at the chapters.

## Publish

`YOUTUBE.md` has the film's address on YouTube, with its title, description, tags and settings, and `SOCIAL.md` the thread
that went out with the chapter videos, and each video's alt text. `thumbnail/` has the picture for it and
`thumbnail.py`, which draws it again (an SVG in Chromium, not an fframes scene).

## Licences

The fonts are EB Garamond, JetBrains Mono and, for the thumbnail, Inter, all under the SIL Open Font License (`licences/`). fframes is MIT. The
compiled `film` program links x264, which is under the GPL; the film and this source are not.
