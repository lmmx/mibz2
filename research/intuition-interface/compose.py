"""A comparison bench, deliberately restricted to the repeated phrase."""
import argparse
import json
from pathlib import Path
import tomllib

from cuts import render_text, score
from derive import account, run
from factor import first_accident, inspect
from ground import ROOT, film, require
from plate import frames
from positions import compare
from transfer import probe, puzzle, solution
from separate import CHANNELS, minimum, trail, worksheet

AUTHOR = ROOT / "author"
SOURCE = "https://github.com/lmmx/mibz2/blob/cd9d5c51fcde14a1a34f096ae3f1b96729369d67/research/explainer-film/SOCIAL-DRAFTING.md#053-louis"


def read(path):
    return tomllib.loads(Path(path).read_text(encoding="utf8"))


def bind(step, scope):
    answer = step["answer"]
    if step["kind"] == "set":
        return "/".join([scope["fixture"], str(scope["primary"]), str(scope["limit"]),
                         ",".join(map(str, answer))])
    if step["kind"] == "entry":
        return f'{answer["start"]}/{bytes(answer["word"]).hex()}/{answer["end"]}'
    raise ValueError("no author anchor here")


def annotate(voice, bindings):
    require(set(voice) == {"line"} and type(voice["line"]) is list, "unknown voice fields")
    for note in voice["line"]:
        require(set(note) == {"credit", "after", "binds", "words"}, "unknown note fields")
        require(all(type(v) is str and v.strip() for v in note.values()), "invalid note")
        require(bindings.get(note["after"]) == note["binds"], "stale voice anchor, review wording")
        if note["credit"] == "draft-053":
            require(note["words"] + "\n" == (AUTHOR / "draft-053.txt").read_text()
                    and note["after"] == "stops", "archival quotation changed")
        else:
            require(note["credit"] == "author", "unknown attribution")
    return voice["line"]


def assemble(spec, voice=None):
    require(set(spec) == {"focus", "route", "first_question", "goal"}, "unknown account field")
    require(spec["route"] in ("forward", "inverse"), "unknown producer")
    require(spec["first_question"] in ("change", "address"), "unknown question")
    require(spec["goal"] == "same bytes and resumption row", "unsupported purpose")
    x = spec["focus"]
    require(type(x) is int and x in (13, 14), "need one of the two repeated phrases")
    y = 13 if x == 14 else 14
    script = account(x, y, spec["route"])
    if spec["first_question"] == "change":
        # Exercise a genuinely different order, as soon as the premises are ready.
        script.insert(4, script.pop(6))
    a = run(script)
    sources = read(ROOT / "evidence/anchors.toml")
    for step in a["steps"]:
        step["evidence"] = sources[step["rule"]]
    a["sources"] = {k: v for k, v in sources.items() if type(v) is str}
    steps = {s["id"]: s for s in a["steps"]}
    bindings = {k: bind(s, a["scope"]) for k, s in steps.items() if s["kind"] in ("set", "entry")}
    edit = score(x)
    require(steps["change"]["answer"] == edit["after"] and
            [steps[key]["answer"] for key in ("one", "next")] == edit["before"],
            "two accounts disagree")
    qs = (("mini", x), ("mini", y))
    study = [minimum(ch) for ch in (*CHANNELS, "future:8")]
    trio = next(row for row in study if row["channel"] == "entry")["lessons"][0]
    questions, answers = worksheet(trio)
    novel = probe()
    return dict(assumptions=spec, derivation=a, bindings=bindings,
                capabilities=inspect(film()), counterexample=first_accident(),
                voice=annotate(voice, bindings) if voice is not None else [],
                edit=edit, media=compare([x, y]), description=render_text(edit), frames=frames(edit),
                minimal=study, trail={c: trail(qs, c) for c in CHANNELS},
                lesson=questions, key=answers, unseen=novel,
                transfer=puzzle(novel), solutions=solution(novel),
                examples=[film().entry(z).record() for z in [x, y]])


def reading(data, include_voice):
    parts = ["The film miniature · original row numbers · bytes before run expansion"]
    for s in data["derivation"]["steps"]:
        parts.append(s["prose"])
        if include_voice:
            for note in data["voice"]:
                if note["after"] == s["id"]:
                    credit = ("Louis Maddox, draft 053" if note["credit"] == "draft-053"
                              else "author")
                    parts.append("⟦" + credit + " · personal wording⟧\n" + note["words"])
    return "\n\n".join(parts) + "\n"


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--account", default=AUTHOR / "study.toml")
    p.add_argument("--voice", default=AUTHOR / "voice.toml")
    p.add_argument("--bindings", action="store_true")
    opts = p.parse_args()
    d = assemble(read(opts.account), None if opts.bindings else read(opts.voice))
    print(json.dumps(d["bindings"], indent=2) if opts.bindings else reading(d, True))
