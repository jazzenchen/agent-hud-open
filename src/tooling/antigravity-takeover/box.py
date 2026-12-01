"""What a case runs in: a synthetic home, a project folder and a fake endpoint
of its own, all inside the container. Nothing here is of the host's."""
import glob
import json
import os
import re
import signal
import subprocess
import sys
import time

AGY = "/opt/agy"
HARNESS = os.path.dirname(os.path.abspath(__file__))
NOTICE = "stopped due to server restart"


def wait(what, until, seconds=40):
    end = time.time() + seconds
    while time.time() < end:
        found = until()
        if found:
            return found
        time.sleep(0.1)
    raise TimeoutError(f"waited {seconds} s for {what}")


def running(words):
    """The processes whose command line starts with `words`."""
    found = []
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            line = open(f"/proc/{pid}/cmdline").read().replace("\0", " ")
        except OSError:
            continue
        if line.startswith(words):
            found.append(int(pid))
    return found


class Box:
    port = 8900

    def __init__(self, name, hooks):
        Box.port += 1
        self.name, self.hooks = name, hooks
        self.root = f"/work/{name}-{Box.port}"
        self.home = f"{self.root}/home"
        self.cli = f"{self.home}/.gemini/antigravity-cli"
        self.project = f"{self.root}/project"
        self.requests_log = f"{self.root}/requests.jsonl"
        self.hook_log = f"{self.root}/hooks.jsonl"
        self.bodies = f"{self.root}/bodies"
        for folder in (self.cli, self.project, self.bodies, f"{self.home}/.gemini/config",
                       f"{self.root}/data"):
            os.makedirs(folder)
        self.env = {
            "PATH": os.environ["PATH"], "LANG": "C.UTF-8", "TERM": "xterm-256color",
            "HOME": self.home, "GEMINI_CLI_HOME": self.home,
            "GEMINI_API_KEY": "made-up-key-not-real",
            "GOOGLE_GEMINI_BASE_URL": f"http://127.0.0.1:{Box.port}",
            "NEST_CAP": os.environ.get("NEST_CAP", "12"), "HOOK_LOG": self.hook_log, "HOLD_RELEASE": f"{self.root}/release",
            "GUARD_DATA": f"{self.root}/data", "GUARD_LOG": f"{self.root}/guard.jsonl",
        }
        self.settings({})
        with open(f"{self.home}/.gemini/config/hooks.json", "w") as out:
            json.dump(hooks(self), out)
        self.server = subprocess.Popen(
            [sys.executable, f"{HARNESS}/fake_gemini.py", str(Box.port)],
            env={**self.env, "FAKE_LOG": self.requests_log, "FAKE_BODIES": self.bodies})
        time.sleep(0.7)
        self.started = []
        self.notes = {}

    def settings(self, more):
        with open(f"{self.cli}/settings.json", "w") as out:
            json.dump({"modelProvider": "gemini", "toolPermission": "always-proceed",
                       "trustedWorkspaces": [self.project], **more}, out)

    def start(self, *arguments, stdin=subprocess.DEVNULL, env=None):
        # agy names its log by the second, and a start in the same one
        # writes over the other's.
        time.sleep(1.1)
        n = len(self.started)
        out, err = open(f"{self.root}/out{n}", "wb"), open(f"{self.root}/err{n}", "wb")
        p = subprocess.Popen([AGY, *arguments], cwd=self.project, stdin=stdin, stdout=out,
                             stderr=err, env={**self.env, **(env or {})}, start_new_session=True)
        p.number = n
        self.started.append(p)
        return p

    def printed(self, p, which="out"):
        return open(f"{self.root}/{which}{p.number}", errors="replace").read()

    def stream(self, text, env=None):
        """As Agent HUD starts one, but with its input left open."""
        p = self.start("--input-format", "stream-json", "--output-format", "stream-json",
                       stdin=subprocess.PIPE, env=env)
        self.say(p, text)
        return p

    def say(self, p, text):
        p.stdin.write((json.dumps({"event": "user", "message": {"content": text}}) + "\n").encode())
        p.stdin.flush()

    def prompt(self, text, *more, seconds=40):
        p = self.start("-p", text, "--output-format", "json", *more)
        try:
            p.wait(seconds)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
            self.notes[f"pid {p.pid}"] = f"still running after {seconds} s, killed"
        return p

    def lines(self, path):
        try:
            return [json.loads(line) for line in open(path) if line.strip()]
        except OSError:
            return []

    def requests(self, mark=None, pid=None):
        return [r for r in self.lines(self.requests_log) if "path" in r
                and (mark is None or f"mark-{mark}" in r["marks"])
                and (pid is None or r["pid"] == pid)]

    def conversation(self, mark):
        for path in glob.glob(f"{self.cli}/brain/*/.system_generated/logs/transcript.jsonl"):
            if f"mark-{mark}" in open(path).read().split("\n")[0]:
                return path.split("/brain/")[1].split("/")[0]

    def transcript(self, conversation):
        path = f"{self.cli}/brain/{conversation}/.system_generated/logs/transcript.jsonl"
        return [(s["step_index"], s["type"], s.get("content") or "") for s in self.lines(path)]

    def resumes(self):
        """(pid, how many) for every process whose log says it resumed."""
        found = []
        for path in sorted(glob.glob(f"{self.cli}/log/*.log")):
            text = open(path, errors="replace").read()
            pid = re.search(r"Starting language server process with pid (\d+)", text)
            for n in re.findall(r"Resuming (\d+) conversation\(s\) interrupted", text):
                found.append((int(pid.group(1)) if pid else None, int(n)))
        return found

    def end(self):
        open(f"{self.root}/release", "w").close()
        for p in self.started:
            if p.poll() is None:
                try:
                    os.killpg(p.pid, signal.SIGKILL)
                except OSError:
                    pass
                p.wait()
        for pid in running("sleep 3"):
            os.kill(pid, signal.SIGKILL)
        self.server.kill()

