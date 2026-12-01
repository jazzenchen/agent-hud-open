"""A hook that only writes down what it was given: the event, the processes
above it and the environment `agy` runs hooks with. It answers nothing."""
import json
import os
import sys
import time


def chain():
    pid, found = os.getppid(), []
    while pid > 1 and len(found) < 12:
        try:
            stat = open(f"/proc/{pid}/stat").read()
            args = open(f"/proc/{pid}/cmdline").read().split("\0")[:4]
        except OSError:
            break
        found.append([pid, args])
        pid = int(stat.rsplit(")", 1)[1].split()[1])
    return found


payload = json.load(sys.stdin)
entry = {"at": round(time.time(), 3), "event": sys.argv[1], "chain": chain(),
         "env": {k: v for k, v in os.environ.items()
                 if k.startswith(("ANTIGRAVITY", "AGY"))},
         "payload": payload}
with open(os.environ["HOOK_LOG"], "a") as out:
    out.write(json.dumps(entry) + "\n")
print('{"decision":"stop"}' if sys.argv[1] == "Stop" else "{}")
