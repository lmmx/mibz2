"""F13. Recheck each external row at the new pin and compute the frozen guards."""
import argparse
import json
import subprocess
import sys

import latest
from direct import C04
from lab import FLAGS,HERE,HOME,run

SAVE=HERE/"results/f13"


def reports(sets):
    SAVE.mkdir(parents=True,exist_ok=True)
    if "c04" in sets:
        latest.CORPORA["c04"]=C04[-2:]
        latest.counts(list(FLAGS),["c04"],existing=True)
        receipt=run(sys.executable,HERE/"admission.py","--split","c04",
                    stdout=subprocess.PIPE).stdout
        (SAVE/"admission-c04.json").write_bytes(receipt)
    for name in sets:
        v=run(sys.executable,HERE/"reservation.py","--split",name,stdout=subprocess.PIPE).stdout
        r=json.loads(v)
        (SAVE/f"guards-{name}.json").write_bytes(v)
        q=r["summary"]["u16"]
        print(name,r["sha"],q["attempted"],q["blocks"],q["reseal"],q["retry"],flush=True)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    names=("held","c07","c06","c05","c04")
    p.add_argument("--split",nargs="+",choices=names,default=names)
    a=p.parse_args()
    reports(a.split)
