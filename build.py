"""Build a self-contained reading, evidence logs and silent projections."""
import argparse
from html import escape
import json
from pathlib import Path
from string import Template

from compose import AUTHOR, SOURCE, assemble, read, reading
from ground import ROOT, film, require
from plate import svg
from positions import address_plate
from verify import check


def dump(obj):
    return json.dumps(obj, sort_keys=True, indent=2, ensure_ascii=False) + "\n"


def cells(word):
    return "".join('<i class="byte">' + ("␣" if c == 32 else escape(chr(c))) + "</i>" for c in word)


def voices(data, anchors):
    result = []
    for note in data["voice"]:
        if note["after"] in anchors:
            credit = (f'<a href="{SOURCE}">Louis Maddox · draft 053</a>'
                      if note["credit"] == "draft-053" else "Author’s note")
            result.append(f'<aside><small>{credit} · personal wording</small>'
                          f'<blockquote>{escape(note["words"])}</blockquote></aside>')
    return "".join(result)


def page(data):
    t = film()
    steps = {s["id"]: s for s in data["derivation"]["steps"]}
    subject, other = data["examples"]
    x, y = subject["start"], subject["end"]
    edit, z = data["edit"], data["edit"]["after"]["end"]
    witness = steps["address"]["witness"]
    n = witness["difference"] + 1
    lanes = []
    for entry in (subject, other):
        a, b = entry["start"], entry["end"]
        future = t.spell(t.walk(b, n))
        require(future[:-1] == bytes(witness["common"]), "wrong continuation")
        lanes.append(f'<div class="lane"><b>{a}</b><div class="bytes">{cells(entry["word"])}</div>'
                     f'<span aria-hidden="true">→</span><b class="destination" data-end="{b}">?</b></div>')
        lanes.append(f'<div class="lane tail" hidden><b>{b}</b><div class="bytes">'
                     f'{cells(future)}</div></div>')

    walks = "\n".join(" → ".join(map(str, t.path(h["start"]))) for h in (subject, other))
    address = f"""
    <section id="address">
      <small>Two occurrences</small>
      <h2>Can the word tell us where to resume?</h2>
      <p>Start at row {x}, then try row {other['start']}. Each time you have just written
      the bytes below. A square open at the top stands for a space.
      Would you use the same destination twice?</p>
      <div class="lanes">{''.join(lanes)}</div>
      <button type="button" id="reveal">Show the destinations</button>
      <div id="continuation" hidden>
        <p>These are the ordinary walks up to the first retained row after departure.</p>
        <pre>{walks}</pre>
        <label for="future">Read ahead from each destination</label>
        <div class="controls"><input type="range" min="0" max="{n}" value="0" id="future">
        <output id="readout" for="future"></output></div>
        <p id="finding" aria-live="polite"></p>
        <p>The entries could share a dictionary word. A lookup by that word alone would have to
        give two different answers. The entries still need a way to say where to go.</p>
      </div>
      {voices(data, ('one', 'other'))}
    </section>"""

    frames = data["frames"]
    stills = "".join(f'<div class="frame" {"" if i == len(frames)-1 else "hidden"}>'
                     f'{svg(edit, at=i)}</div>' for i in range(len(frames)))
    change = f"""
    <section id="change">
      <small>A change to the example</small>
      <h2>Who writes the space?</h2>
      <p>The two lines visit exactly the same rows, from {x} to {z}. Each symbol
      is the byte written on one step. Both hollow squares are spaces. A large ring marks
      a row with its own entry. Which entry writes the last space if we take away
      the ring at row {y}?</p>
      <div class="stage" role="img" aria-label="The upper line groups nine bytes and one space.
      On the lower line one bracket eventually contains all ten bytes.">{stills}</div>
      <div class="controls"><button type="button" id="play">Replay</button>
      <input type="range" id="frame" aria-label="Step through the edit" min="0"
       max="{len(frames)-1}" value="{len(frames)-1}"><output id="phase" for="frame"></output></div>
      <p>Above, row {y} starts the hop that writes the space. Below, with that stop removed,
      the hop from {x} takes in the space and ends at {z}. The ordinary walk still visits
      row {y}. Only the grouping changed.</p>
      {voices(data, ('next',))}
    </section>"""

    sections = dict(address=address, change=change)
    pair = address_plate([h["start"] for h in data["examples"]])
    ordered = "".join(sections[k] for k in steps if k in sections)
    template = Template((ROOT / "page.html").read_text())
    return template.substitute(
        body=ordered, pair=pair, voice=voices(data, ("stops",)), problem=steps["problem"]["prose"],
        scope=steps["stops"]["prose"], saving=escape(steps["saving"]["prose"]),
        trio=escape(data["key"]), questions=escape(data["transfer"]), answers=escape(data["solutions"]),
        narration=escape(reading(data, False)), audit=escape(dump(data["derivation"])),
        ticks=json.dumps([f["ticks"] for f in frames]),
        phases=json.dumps([f["phase"] for f in frames]),
        difference=json.dumps(steps["address"]["prose"]),
    )


def products(data):
    return {
        "index.html": page(data), "inspection.json": dump(data),
        "reading.txt": reading(data, True), "checked.txt": reading(data, False),
        "plate.svg": svg(data["edit"]), "replay.svg": svg(data["edit"], moving=True),
        "positions.svg": address_plate([h["start"] for h in data["examples"]]),
        "try.txt": data["transfer"] + "\n", "key.txt": data["solutions"] + "\n",
    }


def write(folder, spec, voice):
    files = products(assemble(read(spec), read(voice)))
    folder.mkdir(parents=True, exist_ok=True)
    for name, body in files.items():
        (folder / name).write_bytes(body.encode("utf8"))


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--out", type=Path, default=ROOT / "build")
    p.add_argument("--account", type=Path, default=AUTHOR / "study.toml")
    p.add_argument("--voice", type=Path, default=AUTHOR / "voice.toml")
    opts = p.parse_args()
    check()
    write(opts.out, opts.account, opts.voice)
    print(opts.out / "index.html")
