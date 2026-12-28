"""Compose fixed readings, projections and an optional separately credited remark."""
import argparse
from html import escape
import json
from pathlib import Path
import tomllib

from derive import prose
from ground import require
from .derive_pair import run, script
from .edit_pair import STATES, audit, contrast
from .matrix import still
from .projections import challenge, probes
from .separate_pair import report
from .subject import HERE, PIN, Question, reading


def bindings(log):
    steps = {s["id"]: s for s in log["steps"]}
    return {"reason": "|".join([*steps["reason"]["answer"], *log["values"],
                                str(steps["no"]["answer"]), str(steps["yes"]["answer"])])}


def aside(log, voice):
    if voice is None:
        return ""
    # Optional reuse also imports the old demonstration fixtures via compose.
    from compose import annotate
    notes = annotate(voice, bindings(log))
    return "".join('<aside><b>Author · personal wording, unchecked</b><br>' +
                   escape(note["words"]) + '</aside>' for note in notes)


def card(q, data):
    allowed = [" + ".join([q.values[i], q.values[j]]) for i, j in sorted(q.legal)]
    if q.hits:
        i, j = next(iter(q.hits))
        reason = (f"Left {q.values[i]} and right {q.values[j]} are allowed together. "
                  f"Both give {q.inventories[0][i]}.")
    else:
        require(q == Question(), "unlicensed explanation")
        reason = ("The left needs blue and the right needs red. A single x cannot take "
                  "both values in one comparison.")
    return dict(svg=still(q), pairs=allowed, possible=bool(q.hits), reason=reason,
                reports=[data[q.key][m]["same"] for m in ("default", "thorough")])


def artifacts(voice=None):
    observations = reading()
    logs = {route: run(script(route)) for route in ("join", "substitute")}
    cards = {f"{q.right}{int(q.shared)}": card(q, observations) for q in STATES}
    lessons = report()
    inspection = dict(wend=PIN, derivations=logs, control=run(script(), Question("short")),
                      bindings=bindings(logs["join"]), lessons=lessons,
                      edits=audit(), projection=contrast(), factors=probes(), challenge=challenge())
    text = (HERE / "page.html").read_text(encoding="utf-8")
    repeat = observations["repeat/independent"]
    tables = lessons["original"]["tables"]
    proof = "".join("<p>" + escape(s["prose"]) + "</p>" +
                    (aside(logs["join"], voice) if s["id"] == "reason" else "")
                    for s in logs["join"]["steps"])
    followup = inspection["challenge"]
    fields = dict(plain=followup["plain"]["default"], extended=followup["extended"]["default"],
                  spelling=followup["extended"]["left"], cards=json.dumps(cards, sort_keys=True), proof=proof,
                  survivors=tables["matches"]["survivors"],
                  mirror=still(Question("mirror", shared=False)),
                  repeat=", ".join(repeat["left"]), default=repeat["default"]["same"],
                  thorough=repeat["thorough"]["same"])
    # Substitute trusted assets before the escaped personal text.
    for key in sorted(fields, key=lambda k: k == "proof"):
        marker = "@@" + key + "@@"
        require(text.count(marker) == 1, marker)
        text = text.replace(marker, str(fields[key]))
    return {"index.html": text, "inspection.json": json.dumps(inspection, indent=2) + "\n",
            "shared.svg": cards["x1"]["svg"] + "\n", "free.svg": cards["x0"]["svg"] + "\n",
            **{route + ".txt": prose(log) + "\n" for route, log in logs.items()}}


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--out", type=Path, default=HERE / "examples")
    p.add_argument("--voice", type=Path)
    args = p.parse_args()
    voice = tomllib.loads(args.voice.read_text(encoding="utf-8")) if args.voice else None
    products = artifacts(voice)
    args.out.mkdir(exist_ok=True, parents=True)
    for name, text in products.items():
        (args.out / name).write_bytes(text.encode())
    print("Wrote", len(products), "projections to", args.out)
