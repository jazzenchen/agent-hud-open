"""A prototype of the hook guard, for measuring only: it is not the product's.

It keeps which `agy` runs each conversation, and ends a model call for one
that another live `agy` runs. Its first argument is the variant:
  bare     ends the call and says nothing
  message  also injects an `errorMessage`
  retract  bare, and once a takeover was stopped it ends the owner's own next
           call after an answer too, which is the one that carries the notice
"""
import json
import os
import sys
import time


def above():
    """The nearest `agy` above this hook, with its start time."""
    pid = os.getppid()
    while pid > 1:
        stat = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
        if open(f"/proc/{pid}/cmdline").read().split("\0")[0].endswith("agy"):
            return [pid, stat[19]]
        pid = int(stat[1])


def alive(owner):
    try:
        return open(f"/proc/{owner[0]}/stat").read().rsplit(")", 1)[1].split()[19] == owner[1]
    except OSError:
        return False


variant = sys.argv[1]
payload = json.load(sys.stdin)
caller = above()
folder = os.environ["GUARD_DATA"]
record = f"{folder}/{payload['conversationId']}"
stopped = f"{record}.stopped"
try:
    owner = json.load(open(record))
except (OSError, ValueError):
    owner = None
answer, why = {}, "allowed"
if owner and owner != caller and alive(owner):
    answer, why = {"terminationBehavior": "terminate"}, "another agy's"
    open(stopped, "w").close()
    if variant == "message":
        answer["injectSteps"] = [{"errorMessage": {"userMessage": "stopped a second agy"}}]
else:
    with open(record, "w") as out:
        json.dump(caller, out)
    if variant == "retract" and os.path.exists(stopped):
        lines = [line for line in open(payload["transcriptPath"]) if line.strip()]
        if json.loads(lines[-1])["type"] == "PLANNER_RESPONSE":
            os.remove(stopped)
            answer, why = {"terminationBehavior": "terminate"}, "the owner's own"
with open(os.environ["GUARD_LOG"], "a") as out:
    out.write(json.dumps({"at": round(time.time(), 3), "pid": caller[0], "why": why,
                          "conversation": payload["conversationId"]}) + "\n")
print(json.dumps(answer))
