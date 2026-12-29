"""Every case, with no guard and with the prototype guard's variants, run in
the container by run.sh. Prints one line of facts per case and keeps the
evidence (requests, hook calls, transcripts, agy's logs) in /out."""
import glob
import json
import os
import pty
import shutil
import signal
import subprocess
import sys
import time

import acp
from box import HARNESS, NOTICE, AGY, Box, running, wait

PERSISTED = 6  # seconds for agy to write its conversation down, as in issue 1884


def hooks(guard):
    def command(program, argument):
        return [{"type": "command", "command": f"python3 {HARNESS}/{program} {argument}",
                 "timeout": 10}]

    def made(_box):
        entries = {"record": {event: command("record_hook.py", event) for event in
                              ("SessionStart", "PreInvocation", "PostInvocation", "Stop")}}
        if guard != "none":
            entries["guard"] = {"PreInvocation": command("prototype_guard.py", guard)}
        return entries
    return made


class Case:
    def __init__(self, name, guard):
        self.name, self.guard = name, guard
        self.box = Box(name, hooks(guard))
        self.facts = {}

    def victim(self, text, ready, persist=PERSISTED):
        self.a = self.box.stream(text)
        wait("the victim's turn", lambda: ready(self.box))
        time.sleep(persist)
        self.conversation = self.box.conversation("a")
        self.before = self.box.transcript(self.conversation)
        self.requests_before = len(self.box.requests("a"))

    def queued(self):
        """Notices agy wrote for the victim that nobody has read yet."""
        folder = f"{self.box.cli}/brain/{self.conversation}/.system_generated/messages"
        return sum(NOTICE in open(path).read() for path in glob.glob(f"{folder}/*.json"))

    def done(self, attacker=None):
        """What B did, then what A does once its held answer is released."""
        box = self.box
        steps = [s for s in box.transcript(self.conversation) if s not in self.before]
        self.facts["conversations resumed, by log line"] = [n for _, n in box.resumes()]
        self.facts["notices waiting in the victim's messages folder"] = self.queued()
        self.facts["steps written to the victim by then"] = [
            [index, kind, "NOTICE" if NOTICE in text else text[:40]] for index, kind, text in steps[:4]]
        if len(steps) > 4:
            self.facts["steps written to the victim by then"].append(f"and {len(steps) - 4} more")
        open(f"{box.root}/release", "w").close()
        time.sleep(8)
        sent = {"A": 0, "another agy": 0, "A, newest input is the notice": 0}
        for request in box.requests("a")[self.requests_before:]:
            body = json.load(open(f"{box.bodies}/{request['n']:03}.json"))["body"]
            mine = request["pid"] == self.a.pid
            sent["A" if mine else "another agy"] += 1
            if mine and NOTICE in json.dumps(body["contents"][-1]):
                sent["A, newest input is the notice"] += 1
        self.facts["later requests for the victim's conversation"] = sent
        self.facts["A still runs"] = self.a.poll() is None
        calls = box.lines(box.env["GUARD_LOG"])
        for why in ("another agy's", "the owner's own"):
            times = [c["at"] for c in calls if c["why"] == why]
            if times:
                self.facts[f"calls the guard ended ({why})"] = (
                    f"{len(times)} in {times[-1] - times[0]:.1f} s")
        return self

    def keep(self):
        folder = f"/out/{self.name}-{self.guard}"
        shutil.rmtree(folder, ignore_errors=True)
        os.makedirs(folder)
        box = self.box
        for path in (box.requests_log, box.hook_log, box.env["GUARD_LOG"]):
            if os.path.exists(path):
                shutil.copy(path, folder)
        shutil.copytree(box.bodies, f"{folder}/bodies")
        shutil.copytree(f"{box.cli}/log", f"{folder}/log")
        for path in glob.glob(f"{box.cli}/brain/*/.system_generated/**/*", recursive=True):
            if os.path.isfile(path):
                to = folder + "/brain" + path.split("/brain")[1]
                os.makedirs(os.path.dirname(to), exist_ok=True)
                shutil.copy(path, to)
        with open(f"{folder}/facts.json", "w") as out:
            json.dump(self.facts, out, indent=1)


def live(guard, starts=1):
    """A headless run is in a turn; `agy -p` starts for something else."""
    case = Case("live" if starts == 1 else f"live-{starts}-starts", guard)
    case.victim("long job [hold] [mark-a]", lambda box: box.requests("a"))
    for n in range(starts):
        case.box.prompt(f"another job [mark-b{n}]")
    return case.done()


def long_lived(guard):
    """The same, but the second agy stays open for ten seconds."""
    case = Case("live-second-stays", guard)
    case.victim("long job [hold] [mark-a]", lambda box: box.requests("a"))
    case.box.stream("another job [mark-b]")
    time.sleep(10)
    return case.done()


def background(guard):
    """A has answered, and its background command still runs."""
    case = Case("idle-with-background-command", guard)
    case.victim("start it [tool:sleep 300] [mark-a]", lambda box: len(box.requests("a")) >= 2)
    case.box.prompt("another job [mark-b]")
    case.done()
    case.facts["A's background command still runs"] = bool(running("sleep 300"))
    return case


def tool(guard):
    """A's command is running, and A waits for it."""
    case = Case("in-a-command", guard)
    ran = f"{case.box.root}/ran"
    case.victim(f"go [wait:echo ran >> {ran}; sleep 9] [mark-a]", lambda _: os.path.exists(ran),
                persist=2)
    case.box.prompt("another job [mark-b]")
    case.done()
    case.facts["times the command ran"] = len(open(ran).readlines())
    return case


def interactive(guard):
    """The reverse: a headless run is in a turn; the interactive agy starts."""
    case = Case("headless-then-interactive", guard)
    case.victim("long job [hold] [mark-a]", lambda box: box.requests("a"))
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(case.box.project)
        os.execve(AGY, [AGY], case.box.env)
    time.sleep(8)
    case.done()
    os.kill(pid, signal.SIGKILL)
    os.waitpid(pid, 0)
    os.close(fd)
    return case


def interrupted(guard):
    """A is killed in a turn, so nobody runs it; agy starts three times."""
    case = Case("interrupted", guard)
    case.victim("long job [hold] [mark-a]", lambda box: box.requests("a"))
    os.killpg(case.a.pid, signal.SIGKILL)
    case.a.wait()
    open(f"{case.box.root}/release", "w").close()
    for n in range(3):
        case.box.prompt(f"another job [mark-b{n}]")
    return case.done()


def command(*arguments):
    """A command that is no prompt, while A is in a turn."""
    case = Case("command-" + "-".join(a.strip("-/") for a in arguments), "none")
    case.victim("long job [hold] [mark-a]", lambda box: box.requests("a"))
    started = case.box.start(*arguments)
    try:
        started.wait(15)
    except subprocess.TimeoutExpired:
        pass
    time.sleep(1)
    case.done()
    case.facts["its exit code"] = started.poll()
    return case


def nested(guard):
    """Issue 1884: A's own command starts an agy, and the model does what the
    notice says, at most NEST_CAP times."""
    case = Case("nested", guard)
    box = case.box
    a = box.start("-p", "go [nest] [mark-a]")
    end = time.time() + 110
    while a.poll() is None and time.time() < end:
        time.sleep(0.5)
    sent = box.requests("a")
    case.facts = {
        "A ended": a.poll() is not None,
        "conversations resumed, by log line": [n for _, n in box.resumes()],
        "requests for A's conversation, from A": sum(r["pid"] == a.pid for r in sent),
        "and from another agy": sum(r["pid"] != a.pid for r in sent),
        f"agy launches the model asked for (at most {box.env['NEST_CAP']})":
            sum("functionCall" in r["answer"] for r in sent)}
    return case


CASES = {
    "live": [lambda: live("none"), lambda: live("bare"), lambda: live("message"),
             lambda: live("retract"), lambda: live("bare", 3)],
    "second-stays": [lambda: long_lived("none"), lambda: long_lived("bare"),
                     lambda: long_lived("message")],
    "background": [lambda: background("none"), lambda: background("bare")],
    "tool": [lambda: tool("none"), lambda: tool("bare")],
    "interactive": [lambda: interactive("none"), lambda: interactive("bare")],
    "interrupted": [lambda: interrupted("none")],
    "commands": [lambda: command("models"), lambda: command("-p", "/usage"),
                 lambda: command("--version")],
    "usage": [lambda: command("usage", "--json")],
    "nested": [lambda: nested("none"), lambda: nested("bare")],
    **acp.CASES,
}

if __name__ == "__main__":
    print(subprocess.run([AGY, "--version"], capture_output=True, text=True).stdout.strip())
    for name in sys.argv[1:] or CASES:
        for make in CASES[name]:
            try:
                case = make()
            except (TimeoutError, OSError) as error:
                print(f"\n{name}: did not run: {error}", flush=True)
                continue
            print(f"\n{case.name}, guard: {case.guard}")
            for fact, value in case.facts.items():
                print(f"  {fact}: {value}", flush=True)
            case.keep()
            case.box.end()
