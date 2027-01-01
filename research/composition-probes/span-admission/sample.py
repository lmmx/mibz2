"""Side observation of exec-local VmHWM. Never substitutes for the registered RSS rule."""
import json
import os
from pathlib import Path
import sys
import time

parent = sys.argv[1]
root = Path("/proc")
raw = Path(sys.argv[2])
child = None
peak = 0
count = 0
while (root/parent).exists() or child is not None:
    if child is None:
        for pid in sorted((int(n) for n in os.listdir(root) if n.isnumeric()), reverse=True):
            if pid <= int(parent):
                break
            path = root / str(pid)
            try:
                if (path/"comm").read_text().strip() != "ab":
                    continue
                if (path/"stat").read_text().split()[3] != parent:
                    continue
                cmd = (path/"cmdline").read_bytes().decode().split("\0")
                if cmd[1:3] == ["child","mibz2"]:
                    row = len(raw.read_bytes().splitlines())
                    child = path
                    break
            except OSError:
                pass
    if child:
        try:
            status = (child/"status").read_text()
            peak = max(peak,int(status.split("VmHWM:")[1].split()[0]))
            count += 1
        except (OSError,IndexError):
            if count:
                print(json.dumps(dict(row=row,pid=child.name,cmd=cmd[:5],kb=peak,n=count)), flush=True)
            child,peak,count = None,0,0
    time.sleep(0.01)
