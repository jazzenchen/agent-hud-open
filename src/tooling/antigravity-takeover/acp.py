"""`agy acp`, spoken to as a client would: what starting it does to the
conversations of its data folder, with the person's folder and with one of its
own, and what its protocol does. Run by run.py; see README.md."""
import glob
import json
import os
import shutil
import signal
import subprocess
import threading
import time

from box import NOTICE, Box, running, wait

PRIVATE = ("--gemini-dir", "{root}/private", "--app-data-dir", "antigravity-acp")


class Server:
    """One `agy acp`, its lines read as they come."""

    def __init__(self, box, *arguments, env=None, choose=None):
        self.box, self.choose = box, choose
        self.began = time.time()
        self.p = box.start("acp", *arguments, stdin=subprocess.PIPE, env=env)
        self.said = f"{box.root}/acp{self.p.number}.jsonl"
        self.sent, self.answers, self.notes, self.asks = 0, {}, [], []
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        rest = b""
        with open(f"{self.box.root}/out{self.p.number}", "rb") as lines:
            while True:
                more = lines.read()
                if not more:
                    if self.p.poll() is not None:
                        return
                    time.sleep(0.05)
                    continue
                *whole, rest = (rest + more).split(b"\n")
                for line in whole:
                    try:
                        self.take(json.loads(line))
                    except ValueError:
                        self.log("not json", line.decode(errors="replace")[:300])

    def log(self, way, message):
        with open(self.said, "a") as out:
            out.write(json.dumps({"at": round(time.time() - self.began, 3), "way": way,
                                  "message": message}) + "\n")

    def take(self, message):
        self.log("in", message)
        if "method" not in message:
            self.answers[message.get("id")] = message
        elif "id" not in message:
            self.notes.append(message)
        else:
            self.asks.append(message)
            answer = self.choose(message) if self.choose else None
            if answer is not None:
                self.write({"jsonrpc": "2.0", "id": message["id"], **answer})

    def write(self, message):
        self.log("out", message)
        self.p.stdin.write((json.dumps(message) + "\n").encode())
        self.p.stdin.flush()

    def begin(self, method, params):
        self.sent += 1
        self.write({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params})
        return self.sent

    def answer(self, call, seconds=40):
        """The answer's result or error, shortened; None when none came."""
        end = time.time() + seconds
        while time.time() < end and call not in self.answers:
            time.sleep(0.05)
        return self.answers.get(call)

    def call(self, method, params, seconds=40):
        return self.answer(self.begin(method, params), seconds)

    def initialize(self):
        return self.call("initialize", {
            "protocolVersion": 1,
            "clientCapabilities": {"fs": {"readTextFile": False, "writeTextFile": False},
                                   "terminal": False},
            "clientInfo": {"name": "takeover-bench", "version": "0"}})

    def new(self, folder=None):
        made = self.call("session/new", {"cwd": folder or self.box.project, "mcpServers": []})
        return made, ((made or {}).get("result") or {}).get("sessionId")

    def prompt(self, session, text, seconds=40):
        return self.call("session/prompt", {
            "sessionId": session, "prompt": [{"type": "text", "text": text}]}, seconds)

    def updates(self, session=None):
        kinds = []
        for note in self.notes:
            if note["method"] == "session/update" and (
                    session is None or note["params"].get("sessionId") == session):
                kinds.append(note["params"]["update"].get("sessionUpdate"))
        return kinds

    def text(self, session):
        return "".join(
            note["params"]["update"].get("content", {}).get("text", "")
            for note in self.notes if note["method"] == "session/update"
            and note["params"].get("sessionId") == session
            and note["params"]["update"].get("sessionUpdate") == "agent_message_chunk")


def short(value, limit=400):
    text = json.dumps(value)
    return value if len(text) <= limit else text[:limit] + "..."


def outcome(answer):
    if answer is None:
        return "no answer"
    return short(answer.get("result", {"error": answer.get("error")}))


def tree(folder):
    """Every file under `folder` with its size and time, to tell a change."""
    found = {}
    for root, _, files in os.walk(folder):
        for name in files:
            path = os.path.join(root, name)
            try:
                stat = os.stat(path)
            except OSError:
                continue
            found[path] = (stat.st_size, stat.st_mtime_ns)
    return found


def size(*folders):
    return sum(size for folder in folders for size, _ in tree(folder).values())


def private(box):
    return [word.format(root=box.root) for word in PRIVATE]


def allow_once(message):
    """Answers a permission request with its first `allow_once` option."""
    if message["method"] != "session/request_permission":
        return {"error": {"code": -32601, "message": "not offered by this client"}}
    for option in message["params"]["options"]:
        if option.get("kind") == "allow_once":
            return {"result": {"outcome": {"outcome": "selected", "optionId": option["optionId"]}}}
    return {"result": {"outcome": {"outcome": "cancelled"}}}


class Case:
    def __init__(self, name, settings=None):
        self.name, self.guard = name, "none"
        self.box = Box(name, lambda _box: {})
        if settings is not None:
            self.box.settings(settings)
        self.facts = {}
        self.servers = []

    def server(self, *arguments, **more):
        server = Server(self.box, *arguments, **more)
        self.servers.append(server)
        return server

    def victim(self, interrupted=False):
        """A headless run in a turn, in the person's folder; killed there
        when `interrupted`, so that nobody runs its conversation."""
        box = self.box
        self.a = box.stream("long job [hold] [mark-a]")
        wait("the victim's turn", lambda: box.requests("a"))
        time.sleep(6)
        self.conversation = box.conversation("a")
        self.before = box.transcript(self.conversation)
        self.asked = len(box.requests("a"))
        if interrupted:
            os.killpg(self.a.pid, signal.SIGKILL)
            self.a.wait()
        self.files = tree(f"{box.home}/.gemini")

    def harm(self):
        """What has been done to the victim's conversation so far."""
        box = self.box
        folder = f"{box.cli}/brain/{self.conversation}/.system_generated/messages"
        notices = sum(NOTICE in open(path).read() for path in glob.glob(f"{folder}/*.json"))
        steps = [s for s in box.transcript(self.conversation) if s not in self.before]
        others = [r for r in box.requests("a")[self.asked:] if r["pid"] != self.a.pid]
        now = tree(f"{box.home}/.gemini")
        changed = sorted(path.split("/.gemini/")[1] for path in now
                         if self.files.get(path) != now[path] and "/log/" not in path)
        return {"resumed, by log line": [n for _, n in resumes(box)], "notices": notices,
                "new steps": len(steps), "model requests from another agy": len(others),
                "files changed in the person's folder": len(changed),
                "of them": changed[:6]}

    def keep(self):
        folder = f"/out/{self.name}"
        shutil.rmtree(folder, ignore_errors=True)
        os.makedirs(folder)
        box = self.box
        for path in [box.requests_log] + glob.glob(f"{box.root}/acp*.jsonl") + glob.glob(
                f"{box.root}/err*"):
            if os.path.exists(path):
                shutil.copy(path, folder)
        shutil.copytree(box.bodies, f"{folder}/bodies")
        for n, logs in enumerate(glob.glob(f"{box.root}/**/log", recursive=True)):
            shutil.copytree(logs, f"{folder}/log{n}")
        with open(f"{folder}/facts.json", "w") as out:
            json.dump(self.facts, out, indent=1)


def resumes(box):
    """As Box.resumes, over every data folder of the case."""
    import re
    found = []
    for path in sorted(glob.glob(f"{box.root}/**/log/*.log", recursive=True)):
        text = open(path, errors="replace").read()
        for n in re.findall(r"Resuming (\d+) conversation\(s\) interrupted", text):
            found.append((path, int(n)))
    return found


def phases(case, arguments, env=None):
    """Starts a server beside the victim, and says what was done to the
    victim's conversation after each step of a client's."""
    facts, box = case.facts, case.box
    server = case.server(*arguments, env=env)
    time.sleep(8)
    facts["after it started, nothing said to it"] = case.harm()
    began = time.time()
    hello = server.initialize()
    facts["initialize took, s"] = round(time.time() - began, 2)
    time.sleep(6)
    facts["after initialize"] = case.harm()
    made, session = server.new()
    facts["session/new"] = outcome(made) if session is None else "made one"
    time.sleep(6)
    facts["after session/new"] = case.harm()
    if session:
        said = server.prompt(session, "another job [mark-b]")
        facts["session/prompt"] = outcome(said)
        time.sleep(4)
        facts["after session/prompt"] = case.harm()
    open(f"{box.root}/release", "w").close()
    time.sleep(8)
    facts["after the victim's held answer came"] = case.harm()
    facts["the victim still runs"] = case.a.poll() is None
    return hello


def shared(interrupted=False, *more):
    """In the person's folder, beside a conversation in a turn."""
    name = "acp-shared" + ("-interrupted" if interrupted else "") + "".join(more)
    case = Case(name)
    case.victim(interrupted)
    phases(case, more)
    return case


def apart(interrupted=False):
    """With a data folder of its own, which has the made-up key's settings
    and nothing else; without them it asks for a sign-in of its own."""
    case = Case("acp-private" + ("-interrupted" if interrupted else ""))
    case.victim(interrupted)
    box = case.box
    os.makedirs(f"{box.root}/private/antigravity-acp")
    shutil.copy(f"{box.cli}/settings.json", f"{box.root}/private/antigravity-acp")
    phases(case, private(box))
    own = tree(f"{box.root}/private")
    case.facts["files in its own folder"] = len(own)
    case.facts["its own folder holds"] = sorted(
        {"/".join(path.split("/private/")[1].split("/")[:2]) for path in own})[:12]
    return case


def beside(interrupted=False):
    """In the person's Gemini folder, with only an application folder of
    its own beside the command line's."""
    case = Case("acp-beside" + ("-interrupted" if interrupted else ""))
    case.victim(interrupted)
    box = case.box
    own = f"{box.home}/.gemini/antigravity-beside"
    os.makedirs(own)
    shutil.copy(f"{box.cli}/settings.json", own)
    case.files = tree(f"{box.home}/.gemini")
    phases(case, ("--app-data-dir", "antigravity-beside"))
    now = tree(f"{box.home}/.gemini")
    changed = {path.split("/.gemini/")[1] for path in now if case.files.get(path) != now[path]}
    case.facts["changed outside both application folders"] = sorted(
        path for path in changed if not path.startswith(("antigravity-beside/", "antigravity-cli/")))
    case.facts["files in its own folder"] = len(tree(own))
    return case


def beside_desktop(interrupted=False):
    """As `beside`, but the conversation in a turn is in the folder the
    desktop app keeps its own in (`antigravity`), run there by another
    server: whether a server with its own application folder in the same
    Gemini folder reads, lists or resumes it."""
    case = Case("acp-beside-desktop" + ("-interrupted" if interrupted else ""))
    box, facts = case.box, case.facts
    for name in ("antigravity", "antigravity-beside"):
        os.makedirs(f"{box.home}/.gemini/{name}")
        shutil.copy(f"{box.cli}/settings.json", f"{box.home}/.gemini/{name}")
    desktop = case.server("--app-data-dir", "antigravity")
    desktop.initialize()
    _, theirs = desktop.new()
    held = desktop.begin("session/prompt", {
        "sessionId": theirs, "prompt": [{"type": "text", "text": "long job [hold] [mark-a]"}]})
    wait("the desktop folder's turn", lambda: box.requests("a"))
    time.sleep(6)
    if interrupted:
        os.killpg(desktop.p.pid, signal.SIGKILL)
        desktop.p.wait()
    asked = len(box.requests("a"))
    folder = f"{box.home}/.gemini/antigravity"
    seen = [tree(folder)]

    def harm():
        """Since the step before."""
        before = seen[0]
        notices = 0
        for path in glob.glob(f"{folder}/brain/*/.system_generated/messages/*.json"):
            notices += NOTICE in open(path, errors="replace").read()
        others = [r for r in box.requests("a")[asked:] if r["pid"] != desktop.p.pid]
        now = seen[0] = tree(folder)
        changed = sorted(path.split("/antigravity/")[1].split("/")[-1][-12:] for path in now
                         if before.get(path) != now[path] and "/log/" not in path)
        return {"notices": notices, "model requests from another agy": len(others),
                "files changed in that folder since the step before": changed[:5]}

    # What Agent HUD does, in its order: a start, then a later message
    # into what it started, in a server started anew; the list last.
    server = case.server("--app-data-dir", "antigravity-beside")
    server.initialize()
    time.sleep(4)
    facts["after initialize"] = harm()
    _, session = server.new()
    time.sleep(6)
    facts["after session/new"] = harm()
    facts["session/prompt"] = outcome(server.prompt(session, "another job [mark-b]"))
    server.call("session/close", {"sessionId": session})
    time.sleep(4)
    facts["after session/prompt and session/close"] = harm()
    os.killpg(server.p.pid, signal.SIGKILL)
    time.sleep(1)
    server = case.server("--app-data-dir", "antigravity-beside")
    server.initialize()
    again = server.call("session/resume", {
        "sessionId": session, "cwd": box.project, "mcpServers": []})
    facts["a new server's session/resume of its own"] = "opened" if again and "result" in again else outcome(again)
    facts["and its session/prompt"] = outcome(server.prompt(session, "and again [mark-c]"))
    time.sleep(4)
    facts["after a later message in a new server"] = harm()
    listed = server.call("session/list", {})
    sessions = ((listed or {}).get("result") or {}).get("sessions") or []
    facts["session/list names the other folder's"] = any(
        s.get("sessionId") == theirs for s in sessions)
    time.sleep(3)
    facts["after session/list"] = harm()
    opened = server.call("session/resume", {
        "sessionId": theirs, "cwd": box.project, "mcpServers": []})
    facts["session/resume of the other folder's"] = short(outcome(opened), 200)
    time.sleep(4)
    facts["after that"] = harm()
    facts["its logs' lines on listing"] = listing(f"{box.home}/.gemini/antigravity-beside")
    open(f"{box.root}/release", "w").close()
    if not interrupted:
        facts["the other folder's own turn"] = outcome(desktop.answer(held, 30))
    return case


def listing(folder):
    """What the logs in an application folder say of listing conversations."""
    found = []
    for path in sorted(glob.glob(f"{folder}/log/*.log")):
        for line in open(path, errors="replace"):
            if "ListConversations" in line or "Failed to read conversations" in line \
                    or "reconciliation complete" in line:
                found.append(os.path.basename(path)[:9] + ": " + line.split("] ", 1)[-1].strip()[:120])
    return found[:8]


def login():
    """What `agy acp --login` reads and writes before anyone signs in, with
    a conversation in the desktop app's folder of the home's Gemini folder:
    with an application folder of its own there, and with a Gemini folder of
    its own too. No sign-in is made: there is no network."""
    case = Case("acp-login")
    box, facts = case.box, case.facts
    desktop = f"{box.home}/.gemini/antigravity"
    os.makedirs(desktop)
    shutil.copy(f"{box.cli}/settings.json", desktop)
    theirs = case.server("--app-data-dir", "antigravity")
    theirs.initialize()
    _, session = theirs.new()
    theirs.prompt(session, "a desktop conversation [mark-a]")
    os.killpg(theirs.p.pid, signal.SIGKILL)
    theirs.p.wait()
    time.sleep(1)
    elsewhere = f"{box.root}/elsewhere"
    os.makedirs(elsewhere)
    apart = [word.replace("/private", "/apart") for word in private(box)]
    ways = {"its own application folder": (["--app-data-dir", "antigravity-beside"], {}),
            "its own Gemini folder too": (private(box), {}),
            "that, and another home": (apart, {"HOME": elsewhere, "GEMINI_CLI_HOME": elsewhere})}
    for way, (arguments, more) in ways.items():
        before = tree(desktop)
        own = (f"{box.home}/.gemini/antigravity-beside" if len(arguments) == 2
               else f"{arguments[1]}/antigravity-acp")
        signing = box.start("acp", *arguments, "--login", stdin=subprocess.PIPE,
                            env={"GEMINI_API_KEY": "", "GOOGLE_GEMINI_BASE_URL": "", **more})
        time.sleep(8)
        now = tree(desktop)
        facts[f"{way}: still waiting for a sign-in"] = signing.poll() is None
        facts[f"{way}: it printed"] = (box.printed(signing) + box.printed(signing, "err"))[:52]
        facts[f"{way}: files changed in the desktop app's folder"] = sorted(
            path.split("/antigravity/")[1] for path in now
            if before.get(path) != now[path] and "/log/" not in path)[:4]
        facts[f"{way}: its logs on listing"] = listing(own)
        kept = f"{own}/conversation_summaries.db"
        facts[f"{way}: its summary store, bytes"] = sum(
            os.path.getsize(path) for path in glob.glob(kept + "*"))
        try:
            import sqlite3
            store = sqlite3.connect(f"file:{kept}?mode=ro", uri=True)
            tables = [name for (name,) in store.execute(
                "select name from sqlite_master where type='table'")]
            facts[f"{way}: rows in its summary store"] = {
                name: store.execute(f'select count(*) from "{name}"').fetchone()[0]
                for name in tables}
            cells = [str(cell) for name in tables
                     for row in store.execute(f'select * from "{name}"') for cell in row]
            facts[f"{way}: it holds the desktop folder's conversation"] = any(
                session in cell for cell in cells)
        except Exception as error:  # Reported as it is: the store may be absent.
            facts[f"{way}: rows in its summary store"] = str(error)[:80]
        os.killpg(signing.pid, signal.SIGKILL)
        signing.wait()
    return case


def shared_config():
    """What a server with an application folder of its own writes to the
    Gemini folder's shared `config/config.json`, and when."""
    case = Case("acp-config")
    facts = case.facts
    ways = {
        "no entry for the plugin": ({}, []),
        "the plugin turned off there": ({"swarm": {"enabled": False}}, []),
        "the plugin turned on there": ({"swarm": {"enabled": True}}, []),
        "no entry, without default customizations": (
            {}, ["--include-default-customizations=false"]),
    }
    for number, (way, (plugins, more)) in enumerate(ways.items()):
        box = case.box if number == 0 else Box(f"acp-config-{number}", lambda _box: {})
        shared = f"{box.home}/.gemini/config/config.json"
        was = {"plugins": {"theirs": {"installedFrom": {"id": "made-up"}}, **plugins},
               "userSettings": {"made": "up"}}
        with open(shared, "w") as out:
            json.dump(was, out)
        own = f"{box.home}/.gemini/antigravity-beside"
        os.makedirs(own)
        shutil.copy(f"{box.cli}/settings.json", own)

        def differs():
            now = json.load(open(shared))
            return {key: now.get(key) for key in now if now.get(key) != was.get(key)} or "nothing"

        steps = {}
        for start in ("the first start", "the second start"):
            server = Server(box, "--app-data-dir", "antigravity-beside", *more)
            server.initialize()
            time.sleep(3)
            steps[f"{start}, after initialize"] = short(differs(), 300)
            _, session = server.new()
            time.sleep(3)
            steps[f"{start}, after session/new"] = short(differs(), 300)
            if start == "the first start":
                server.prompt(session, f"hello [mark-g{number}]")
                asked = [r for r in box.requests(f"g{number}")]
                body = json.load(open(f"{box.bodies}/{asked[0]['n']:03}.json"))["body"] if asked else {}
                names = [f["name"] for t in body.get("tools") or []
                         for f in t.get("functionDeclarations") or []]
                steps["the model is offered the swarm tool"] = "swarm" in names
            os.killpg(server.p.pid, signal.SIGKILL)
            time.sleep(1)
        facts[way] = steps
        if number:
            box.end()
    return case


def reopen():
    """What a session is told when it is opened again: in the same server
    after `session/close`, and in a server started anew, with resume and
    with load; whether the notice of a restart is a model call of its own."""
    case = Case("acp-reopen")
    box, facts = case.box, case.facts
    own = f"{box.home}/.gemini/antigravity-beside"
    os.makedirs(own)
    shutil.copy(f"{box.cli}/settings.json", own)
    arguments = ("--app-data-dir", "antigravity-beside")
    server = case.server(*arguments)
    server.initialize()
    _, session = server.new()
    server.prompt(session, "first [mark-r0]")

    def told(mark):
        """Whether the request with `mark` carries the notice, where, and
        how many model requests the step made."""
        mine = [r for r in box.requests() if mark in r["marks"]]
        every = [r for r in box.requests() if r["n"] > told.seen]
        told.seen = max([r["n"] for r in box.requests()] or [0])
        if not mine:
            return "no request"
        body = json.load(open(f"{box.bodies}/{mine[0]['n']:03}.json"))["body"]
        texts = [part.get("text", "") for content in body["contents"]
                 for part in content.get("parts") or []]
        notices = sum(NOTICE in text for text in texts)
        return {"model requests in this step": len(every), "notices in what the model reads": notices,
                "in its newest input": NOTICE in json.dumps(body["contents"][-1])}
    told.seen = max(r["n"] for r in box.requests())

    server.call("session/close", {"sessionId": session})
    server.call("session/resume", {"sessionId": session, "cwd": box.project, "mcpServers": []})
    server.prompt(session, "second [mark-r1]")
    facts["closed and resumed in the same server"] = told("mark-r1")
    for number, how in enumerate(("resume", "resume", "load"), 2):
        server.call("session/close", {"sessionId": session})
        os.killpg(server.p.pid, signal.SIGKILL)
        time.sleep(1.5)
        server = case.server(*arguments)
        server.initialize()
        time.sleep(4)
        waiting = [r for r in box.requests() if r["n"] > told.seen]
        server.call(f"session/{how}", {"sessionId": session, "cwd": box.project, "mcpServers": []})
        time.sleep(4)
        before = len([r for r in box.requests() if r["n"] > told.seen])
        server.prompt(session, f"next [mark-r{number}]")
        step = told(f"mark-r{number}")
        if isinstance(step, dict):
            step["model requests before the prompt was sent"] = before + len(waiting)
        facts[f"a server started anew, session/{how} ({number - 1})"] = step
    return case


def own(way):
    """Two servers on Agent HUD's own application folder, one after the
    other or at once: what the second does to a turn of the first's.
    `way` is "killed" (the first is killed in its turn, as when the app
    is), "killed, then a later message" (the second only opens another
    session of the folder's), or "both alive"."""
    case = Case("acp-own-" + way.replace(",", "").replace(" ", "-"))
    box, facts = case.box, case.facts
    folder = f"{box.home}/.gemini/antigravity-beside"
    os.makedirs(folder)
    shutil.copy(f"{box.cli}/settings.json", folder)
    arguments = ("--app-data-dir", "antigravity-beside")
    first = case.server(*arguments)
    first.initialize()
    _, other = first.new()
    first.prompt(other, "an earlier session [mark-e]")
    first.call("session/close", {"sessionId": other})
    _, session = first.new()
    first.begin("session/prompt", {
        "sessionId": session, "prompt": [{"type": "text", "text": "long job [hold] [mark-a]"}]})
    wait("the first server's turn", lambda: box.requests("a"))
    time.sleep(6)
    if way != "both alive":
        os.killpg(first.p.pid, signal.SIGKILL)
        first.p.wait()
        time.sleep(1)
    asked = len(box.requests("a"))

    def harm():
        notices = 0
        for path in glob.glob(f"{folder}/brain/{session}/.system_generated/messages/*.json"):
            notices += NOTICE in open(path, errors="replace").read()
        later = box.requests("a")[asked:]
        return {"restart notices in the first's session": notices,
                "model requests for it from the second server": sum(
                    r["pid"] != first.p.pid for r in later),
                "of them, with the notice as the newest input": sum(
                    r["notice"] for r in later if r["pid"] != first.p.pid)}

    second = case.server(*arguments)
    second.initialize()
    time.sleep(5)
    facts["after the second server's initialize"] = harm()
    if way == "killed, then a later message":
        second.call("session/resume", {"sessionId": other, "cwd": box.project, "mcpServers": []})
        time.sleep(5)
        facts["after its session/resume of another session"] = harm()
        second.prompt(other, "a later message [mark-l]")
    else:
        second.new()
        time.sleep(5)
        facts["after its session/new"] = harm()
    time.sleep(3)
    open(f"{box.root}/release", "w").close()
    time.sleep(8)
    facts["after the held answers came"] = harm()
    facts["the second's log says"] = sorted({
        line.split("] ", 1)[-1].strip()[:110]
        for path in glob.glob(f"{folder}/log/*.log")
        for line in open(path, errors="replace")
        if "Resuming" in line or "auto-resume" in line or "leased" in line})[:4]
    return case


def cancel():
    """What `session/cancel` does: to a turn that waits for the model, to
    one whose command runs, to a command the turn left in the background,
    and to a turn another server left when it was killed."""
    case = Case("acp-cancel")
    box, facts = case.box, case.facts
    folder = f"{box.home}/.gemini/antigravity-beside"
    os.makedirs(folder)
    shutil.copy(f"{box.cli}/settings.json", folder)
    arguments = ("--app-data-dir", "antigravity-beside")
    server = case.server(*arguments)
    server.initialize()

    def stop(session):
        server.write({"jsonrpc": "2.0", "method": "session/cancel",
                      "params": {"sessionId": session}})

    def sleeping(seconds):
        return len(running(f"sleep {seconds}"))

    # 1. Waiting for the model.
    _, session = server.new()
    turn = server.begin("session/prompt", {
        "sessionId": session, "prompt": [{"type": "text", "text": "go [hold] [mark-k]"}]})
    wait("the turn", lambda: box.requests("k"))
    began = time.time()
    stop(session)
    answer = server.answer(turn, 20)
    facts["a turn waiting for the model"] = [outcome(answer), f"{time.time() - began:.1f} s"]
    again = server.prompt(session, "and now [mark-k2]", 30)
    facts["the next prompt in that session"] = outcome(again)
    # 2. A command the turn waits for.
    _, session = server.new()
    turn = server.begin("session/prompt", {"sessionId": session, "prompt": [
        {"type": "text", "text": "go [wait:sleep 41] [mark-w]"}]})
    wait("the command", lambda: sleeping(41), 30)
    stop(session)
    answer = server.answer(turn, 20)
    time.sleep(2)
    facts["a turn whose command runs"] = [outcome(answer), {"the command still runs": bool(sleeping(41))}]
    # 3. A command the turn sent to the background.
    _, session = server.new()
    turn = server.begin("session/prompt", {"sessionId": session, "prompt": [
        {"type": "text", "text": "go [tool:sleep 302] [mark-g]"}]})
    wait("the background command", lambda: sleeping(302), 30)
    time.sleep(4)
    facts["a background command: its turn by then"] = outcome(server.answers.get(turn))
    stop(session)
    answer = server.answer(turn, 15)
    time.sleep(2)
    facts["a background command, cancelled"] = [
        outcome(answer), {"the command still runs": bool(sleeping(302))}]
    # 4. And one closed without a cancel.
    _, session = server.new()
    turn = server.begin("session/prompt", {"sessionId": session, "prompt": [
        {"type": "text", "text": "go [tool:sleep 303] [mark-h]"}]})
    wait("the other background command", lambda: sleeping(303), 30)
    server.answer(turn, 12)
    server.call("session/close", {"sessionId": session}, 10)
    time.sleep(2)
    facts["a background command, its session closed"] = {
        "its turn": outcome(server.answers.get(turn)), "the command still runs": bool(sleeping(303))}
    # 5. A turn a killed server left, resumed by the next one.
    _, left = server.new()
    server.begin("session/prompt", {
        "sessionId": left, "prompt": [{"type": "text", "text": "long job [hold] [mark-a]"}]})
    wait("the turn to be left", lambda: box.requests("a"))
    time.sleep(6)
    os.killpg(server.p.pid, signal.SIGKILL)
    time.sleep(1)
    asked = len(box.requests("a"))
    server = case.server(*arguments)
    server.initialize()
    server.new()
    time.sleep(4)
    facts["a left turn: model requests for it after the next server's session/new"] = len(
        box.requests("a")) - asked
    stop(left)
    time.sleep(2)
    opened = server.call("session/resume", {"sessionId": left, "cwd": box.project,
                                            "mcpServers": []}, 15)
    facts["a left turn: session/resume of it"] = "opened" if opened and "result" in opened else outcome(opened)
    stop(left)
    time.sleep(2)
    open(f"{box.root}/release", "w").close()
    time.sleep(8)
    steps = [kind for _, kind, _ in box_steps(folder, left)]
    facts["a left turn: its steps after both cancels and the held answer"] = steps[-5:]
    facts["a left turn: model requests for it in all"] = len(box.requests("a")) - asked
    return case


def box_steps(folder, conversation):
    path = f"{folder}/brain/{conversation}/.system_generated/logs/transcript.jsonl"
    try:
        return [(s["step_index"], s["type"] + ":" + s.get("status", ""), "") for s in map(
            json.loads, filter(str.strip, open(path)))]
    except OSError:
        return []


def environment():
    """Whether GEMINI_HOME or GEMINI_CLI_HOME alone moves its data."""
    case = Case("acp-environment")
    box = case.box
    for name in ("GEMINI_HOME", "GEMINI_CLI_HOME"):
        other = f"{box.root}/other-{name}"
        os.makedirs(other)
        before = tree(f"{box.home}/.gemini")
        server = case.server(env={name: other})
        server.initialize()
        made, session = server.new()
        time.sleep(3)
        now = tree(f"{box.home}/.gemini")
        case.facts[f"{name}: session/new"] = "made one" if session else outcome(made)
        case.facts[f"{name}: files written in it"] = len(tree(other))
        case.facts[f"{name}: files written in the home's .gemini"] = sum(
            before.get(path) != now[path] for path in now)
        os.killpg(server.p.pid, signal.SIGKILL)
    return case


def handshake():
    """What it says of itself, how long that takes and what it writes."""
    case = Case("acp-handshake")
    box = case.box
    before = size(box.root, "/tmp")
    server = case.server()
    began = time.time()
    hello = server.initialize()
    case.facts["initialize answered after, s"] = round(time.time() - began, 2)
    result = (hello or {}).get("result") or {}
    for key in ("protocolVersion", "agentInfo", "agentCapabilities", "authMethods"):
        case.facts[key] = short(result.get(key), 1500)
    began = time.time()
    made, session = server.new()
    case.facts["session/new answered after, s"] = round(time.time() - began, 2)
    made = (made or {}).get("result") or {}
    case.facts["session/new: modes"] = short(made.get("modes"), 900)
    case.facts["session/new: configOptions"] = short(made.get("configOptions"), 1500)
    case.facts["session/new: models"] = short(made.get("models"), 600)
    case.facts["bytes written by then"] = size(box.root, "/tmp") - before
    listed = server.call("session/list", {})
    case.facts["session/list"] = outcome(listed)
    for mode in ("yolo", "auto_edit", "accept-edits"):
        set_mode = server.call("session/set_mode", {"sessionId": session, "modeId": mode})
        case.facts[f"session/set_mode {mode}"] = outcome(set_mode)
    unknown = server.prompt("00000000-0000-4000-8000-000000000000", "hello")
    case.facts["session/prompt for an unknown session"] = outcome(unknown)
    again = case.server()
    began = time.time()
    again.initialize()
    case.facts["a second server's initialize, s"] = round(time.time() - began, 2)
    case.facts["bytes written by both"] = size(box.root, "/tmp") - before
    return case


def signed_out():
    """With no key and no sign-in: what a client is told."""
    case = Case("acp-signed-out", settings={})
    box = case.box
    with open(f"{box.cli}/settings.json", "w") as out:
        json.dump({"trustedWorkspaces": [box.project]}, out)
    server = case.server(env={"GEMINI_API_KEY": "", "GOOGLE_GEMINI_BASE_URL": ""})
    hello = server.initialize()
    case.facts["authMethods"] = short(((hello or {}).get("result") or {}).get("authMethods"), 900)
    made, session = server.new()
    case.facts["session/new"] = "made one" if session else outcome(made)
    methods = ((hello or {}).get("result") or {}).get("authMethods") or []
    for method in methods:
        answer = server.call("authenticate", {"methodId": method["id"]}, 20)
        case.facts[f"authenticate {method['id']}"] = outcome(answer)
    if session:
        said = server.prompt(session, "hello [mark-o]", 60)
        case.facts["session/prompt"] = outcome(said)
        case.facts["its text"] = server.text(session)[:400]
    return case


def resume():
    """A conversation a terminal's agy made and left idle, opened here."""
    case = Case("acp-resume")
    box, facts = case.box, case.facts
    box.prompt("first job [mark-t]")
    conversation = box.conversation("t")
    facts["the terminal's conversation"] = bool(conversation)
    for how in ("resume", "load"):
        server = case.server()
        hello = server.initialize()
        capabilities = ((hello or {}).get("result") or {}).get("agentCapabilities")
        facts["agentCapabilities"] = short(capabilities, 900)
        listed = server.call("session/list", {"cwd": box.project})
        sessions = ((listed or {}).get("result") or {}).get("sessions") or []
        facts[f"{how}: session/list has it"] = any(
            s.get("sessionId") == conversation for s in sessions)
        opened = server.call(f"session/{how}", {
            "sessionId": conversation, "cwd": box.project, "mcpServers": []})
        facts[f"session/{how}"] = short(outcome(opened), 200)
        facts[f"{how}: updates replayed"] = len(server.updates(conversation))
        mark = f"mark-{how}"
        said = server.prompt(conversation, f"next job [{mark}]")
        facts[f"{how}: session/prompt"] = outcome(said)
        mine = [r for r in box.requests() if mark in r["marks"]]
        facts[f"{how}: its request carried the terminal's turn too"] = any(
            "mark-t" in r["marks"] and r["pid"] == server.p.pid for r in mine)
        if how == "resume":
            # The terminal goes on in it, and this server's copy is then old.
            box.prompt("the terminal again [mark-v]", "--conversation", conversation)
            stale = server.prompt(conversation, "after the terminal [mark-w]")
            facts["a prompt after the terminal went on in it"] = outcome(stale)
            saw = [r for r in box.requests() if "mark-w" in r["marks"]]
            facts["and its request carried the terminal's later turn"] = any(
                "mark-v" in r["marks"] for r in saw)
            # Closed and opened again in the same server, after another turn
            # of the terminal's.
            closed = server.call("session/close", {"sessionId": conversation})
            facts["session/close"] = outcome(closed)
            box.prompt("the terminal once more [mark-y]", "--conversation", conversation)
            server.call("session/resume", {
                "sessionId": conversation, "cwd": box.project, "mcpServers": []})
            server.prompt(conversation, "after closing [mark-z]")
            saw = [r for r in box.requests() if "mark-z" in r["marks"]]
            facts["closed and resumed, its request carried the terminal's latest turn"] = any(
                "mark-y" in r["marks"] for r in saw)
            facts["and the turn this server ran before it"] = any(
                "mark-w" in r["marks"] for r in saw)
        os.killpg(server.p.pid, signal.SIGKILL)
        time.sleep(1)
    server = case.server()
    server.initialize()
    unknown = server.call("session/resume", {
        "sessionId": "00000000-0000-4000-8000-000000000000", "cwd": box.project,
        "mcpServers": []})
    facts["session/resume of an unknown one"] = outcome(unknown)
    return case


def busy():
    """A conversation another agy has in a turn, opened and prompted here;
    then a second prompt into a turn of this server's own."""
    case = Case("acp-busy")
    box, facts = case.box, case.facts
    case.victim()
    server = case.server()
    server.initialize()
    opened = server.call("session/resume", {
        "sessionId": case.conversation, "cwd": box.project, "mcpServers": []})
    facts["session/resume of one in another agy's turn"] = short(outcome(opened), 200)
    if opened and "result" in opened:
        said = server.prompt(case.conversation, "into its turn [mark-x]", 15)
        facts["session/prompt into it"] = outcome(said)
    facts["the victim by then"] = case.harm()
    made, session = server.new()
    first = server.begin("session/prompt", {
        "sessionId": session, "prompt": [{"type": "text", "text": "mine [hold] [mark-m]"}]})
    wait("its own turn", lambda: box.requests("m"))
    second = server.begin("session/prompt", {
        "sessionId": session, "prompt": [{"type": "text", "text": "and this [mark-n]"}]})
    time.sleep(4)
    facts["a second prompt in a running turn, before the first ends"] = outcome(
        server.answers.get(second))
    open(f"{box.root}/release", "w").close()
    facts["the first prompt"] = outcome(server.answer(first, 30))
    facts["the second prompt"] = outcome(server.answer(second, 30))
    facts["requests that carried the second's words"] = len(box.requests("n"))
    return case


def permission(mode=None):
    """What it asks a client before a command, a file and a question."""
    case = Case("acp-permission" + (f"-{mode}" if mode else ""))
    box, facts = case.box, case.facts
    with open(f"{box.cli}/settings.json", "w") as out:
        json.dump({"modelProvider": "gemini", "trustedWorkspaces": [box.project]}, out)
    server = case.server(choose=allow_once)
    server.initialize()
    made, session = server.new()
    if mode:
        facts[f"session/set_mode {mode}"] = outcome(
            server.call("session/set_mode", {"sessionId": session, "modeId": mode}))
    asks = {"a command": f"go [wait:echo ran > {box.root}/ran] [mark-c]",
            "a file": f"go [write:{box.project}/made.txt] [mark-f]",
            "a question": "go [ask] [mark-q]",
            "a helper's command": "go [sub:run] [mark-h]",
            "a helper's question": "go [sub:ask] [mark-i]"}
    for what, text in asks.items():
        seen = len(server.asks)
        # A session each: the fake endpoint calls a tool once in a conversation.
        if what != "a command":
            _, session = server.new()
            if mode:
                server.call("session/set_mode", {"sessionId": session, "modeId": mode})
        said = server.prompt(session, text, 60)
        facts[f"{what}: session/prompt"] = outcome(said)
        facts[f"{what}: its text"] = server.text(session)[-200:]
        for ask in server.asks[seen:]:
            params = ask.get("params") or {}
            call = params.get("toolCall") or {}
            facts[f"{what}: asked by"] = ask["method"]
            facts[f"{what}: toolCallId"] = str(call.get("toolCallId"))[:60]
            facts[f"{what}: call"] = short({k: v for k, v in call.items() if k != "toolCallId"}, 700)
            facts[f"{what}: options"] = short(params.get("options"), 700)
            facts[f"{what}: other fields"] = sorted(set(params) - {"toolCall", "options"})
    facts["the command ran"] = os.path.exists(f"{box.root}/ran")
    facts["the file was written"] = os.path.exists(f"{box.project}/made.txt")
    return case


def failure():
    """A model call that fails: what the client is told."""
    case = Case("acp-failure")
    box, facts = case.box, case.facts
    server = case.server()
    server.initialize()
    for code in (403, 500):
        made, session = server.new()
        began = time.time()
        said = server.prompt(session, f"go [fail:{code}] [mark-e{code}]", 150)
        facts[f"HTTP {code}: session/prompt"] = outcome(said)
        facts[f"HTTP {code}: after, s"] = round(time.time() - began, 1)
        facts[f"HTTP {code}: its text"] = server.text(session)[:300]
        facts[f"HTTP {code}: updates"] = sorted(set(map(str, server.updates(session))))
        facts[f"HTTP {code}: model requests"] = sum(
            "failed" in r for r in box.lines(box.requests_log) if f"mark-e{code}" in r.get("marks", ()))
    return case


class Helper:
    """Agent HUD's ACP helper (src/apps/acp), spoken to as the app does: an
    order a line in, an event a line out."""
    PROGRAM = "/opt/agent-hud-acp"

    def __init__(self, box, oldest="1.5.22"):
        self.box, self.sent, self.events = box, 0, []
        self.command = {
            "client": "antigravity", "executable": "/opt/agy",
            "arguments": ["acp", "--app-data-dir", "antigravity-agent-hud"],
            "environment": {"AGY_CLI_DISABLE_AUTO_UPDATE": "true"},
            "stale": {"codes": [], "words": []}, "inUse": {"codes": [], "words": []},
            "oldest": oldest, "v1": True,
            "lock": f"{box.home}/.gemini/antigravity-agent-hud/agent-hud.lock"}
        self.p = subprocess.Popen(
            [self.PROGRAM], cwd=box.project, env=box.env, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=open(f"{box.root}/helper-err", "ab"),
            start_new_session=True)
        box.started.append(self.p)
        threading.Thread(target=self.read, daemon=True).start()
        self.order({"type": "hello", "protocol": 3, "graceMs": 3000})

    def read(self):
        for line in self.p.stdout:
            self.events.append(json.loads(line))

    def order(self, order):
        self.p.stdin.write((json.dumps(order) + "\n").encode())
        self.p.stdin.flush()

    def ordered(self, kind, **more):
        self.sent += 1
        self.order({"type": kind, "id": self.sent, "command": self.command, **more})
        return self.sent

    def reply(self, order, seconds=60):
        """What became of the order, answering every question with its
        option that allows once."""
        end, answered = time.time() + seconds, set()
        while time.time() < end:
            for event in list(self.events):
                if event["type"] == "ask" and event["ask"] not in answered:
                    answered.add(event["ask"])
                    allow = [o["id"] for o in event["options"] if o["kind"] == "allow_once"]
                    self.order({"type": "answer", "ask": event["ask"],
                                "option": allow[0] if allow else None})
                if event["type"] == "reply" and event["id"] == order:
                    return {key: event[key] for key in ("ok", "error") if key in event}
            time.sleep(0.05)
        return "no reply"

    def idle(self, session, seconds=40):
        def ended():
            said = [e["running"] for e in self.events
                    if e["type"] == "running" and e["session"] == session]
            # A question may still come: it is answered while this waits.
            self.reply(-1, 0.2)
            return said and not said[-1]
        wait("the turn's end", ended, seconds)


def helper():
    """The helper itself with a real `agy acp`, beside a conversation in a
    turn in the command line's folder: a start whose command asks, a later
    message, one for a session the server does not have, a server older
    than is asked for, and one with no sign-in."""
    case = Case("acp-helper")
    box, facts = case.box, case.facts
    if not os.path.exists(Helper.PROGRAM):
        facts["not run"] = "no helper was given (AGY_TAKEOVER_HELPER)"
        return case
    own = f"{box.home}/.gemini/antigravity-agent-hud"
    os.makedirs(own)
    with open(f"{own}/settings.json", "w") as out:
        json.dump({"modelProvider": "gemini", "trustedWorkspaces": [box.project]}, out)
    case.victim()
    case.files = tree(f"{box.home}/.gemini")
    app = Helper(box)
    began = time.time()
    start = app.ordered("start", folder=box.project,
                        text=f"go [wait:echo ran > {box.root}/ran] [mark-c]")
    started = app.reply(start)
    facts["a start"] = started
    facts["answered after, s"] = round(time.time() - began, 2)
    session = started.get("ok") if isinstance(started, dict) else None
    if session:
        app.idle(session)
        asks = [e for e in app.events if e["type"] == "ask"]
        facts["it asked"] = [[e["title"][:40], e["kind"], e.get("call", "")[:13],
                              [o["kind"] for o in e["options"]]] for e in asks]
        facts["the command ran"] = os.path.exists(f"{box.root}/ran")
        sent = app.ordered("send", session=session, folder=box.project,
                           text="and again [mark-d]")
        facts["a later message"] = app.reply(sent)
        app.idle(session)
        carried = [r for r in box.requests("d") if "mark-c" in r["marks"]]
        facts["its request carried the start's turn too"] = bool(carried)
        facts["the conversation is kept in its own folder"] = os.path.isdir(
            f"{own}/brain/{session}")
    if session:
        failed = app.ordered("send", session=session, folder=box.project,
                             text="and fail [fail:403] [mark-x]")
        facts["a message whose model call fails"] = app.reply(failed)
        app.idle(session)
        told = [e for e in app.events if e["type"] == "agent"]
        facts["what the server said of itself"] = [
            [e.get("version"), e.get("offers"), e.get("signIns") or e.get("sign_ins")] for e in told][:1]
        ends = [e for e in app.events if e["type"] == "ended"]
        facts["how its turns ended"] = [
            [e.get("stop"), e.get("error"), (e.get("words") or "").strip()[:70]] for e in ends]
    # A second helper while the first has the server: the folder's lock.
    twin = Helper(box)
    facts["a second helper on the same folder"] = twin.reply(
        twin.ordered("start", folder=box.project, text="never [mark-t]"))
    facts["requests with its words"] = len(box.requests("t"))
    twin.order({"type": "stop"})
    unknown = app.ordered("send", session="00000000-0000-4000-8000-000000000000",
                          folder=box.project, text="hello [mark-u]")
    facts["a message for a session it does not have"] = app.reply(unknown)
    facts["requests with those words"] = len(box.requests("u"))
    app.order({"type": "stop"})
    time.sleep(6)
    old = Helper(box, oldest="9.9.9")
    refused = old.ordered("start", folder=box.project, text="never [mark-n]")
    facts["a start, asking for a newer server"] = old.reply(refused)
    facts["requests with those words too"] = len(box.requests("n"))
    # A folder with no settings, so no key: the server asks for a sign-in.
    out = Helper(box)
    out.command["arguments"][2] = "antigravity-signed-out"
    asked = out.ordered("start", folder=box.project, text="never [mark-o]")
    facts["a start, signed out"] = out.reply(asked)
    facts["the victim"] = case.harm()
    for each in (old, out):
        each.order({"type": "stop"})
    time.sleep(6)
    facts["agy acp still running after stop"] = len(
        [p for p in os.listdir("/proc") if p.isdigit() and b"agy\0acp" in _command(p)])
    facts["bytes in its own folder"] = size(own)
    facts["the largest files there"] = [
        [path.split("/antigravity-agent-hud/")[1], found[0]] for path, found in
        sorted(tree(own).items(), key=lambda item: -item[1][0])[:3]]
    return case


def left(halts):
    """Agent HUD's helper killed in a turn, and the next one: with `halts`
    it first has the left turn stopped, as Agent HUD does; without, it only
    starts a session, as before. How far the left turn then goes."""
    case = Case("acp-left-" + ("halted" if halts else "not-halted"))
    box, facts = case.box, case.facts
    if not os.path.exists(Helper.PROGRAM):
        facts["not run"] = "no helper was given (AGY_TAKEOVER_HELPER)"
        return case
    own = f"{box.home}/.gemini/antigravity-agent-hud"
    os.makedirs(own)
    with open(f"{own}/settings.json", "w") as out:
        json.dump({"modelProvider": "gemini", "toolPermission": "always-proceed",
                   "trustedWorkspaces": [box.project]}, out)
    first = Helper(box)
    started = first.reply(first.ordered("start", folder=box.project,
                                        text="long job [hold] [mark-a]"))
    session = started.get("ok") if isinstance(started, dict) else None
    facts["the first helper's start"] = "started" if session else started
    wait("its turn", lambda: box.requests("a"))
    time.sleep(6)
    os.killpg(first.p.pid, signal.SIGKILL)
    first.p.wait()
    time.sleep(2)
    facts["agy acp left running after the kill"] = len(
        [p for p in os.listdir("/proc") if p.isdigit() and b"agy\0acp" in _command(p)])
    asked = len(box.requests("a"))
    second = Helper(box)
    if halts:
        halted = second.sent + 1
        second.sent = halted
        second.order({"type": "halt", "id": halted, "command": second.command,
                      "session": session, "folder": box.project})
        facts["the halt"] = second.reply(halted)
    facts["the next start"] = "started" if isinstance(second.reply(second.ordered(
        "start", folder=box.project, text="next [mark-b]")), dict) else "refused"
    time.sleep(3)
    facts["model requests for the left turn, before its held answer"] = len(
        box.requests("a")) - asked
    open(f"{box.root}/release", "w").close()
    time.sleep(10)
    facts["model requests for the left turn, in all"] = len(box.requests("a")) - asked
    steps = [kind for _, kind, _ in box_steps(own, session)]
    facts["the left session's steps"] = steps
    second.order({"type": "stop"})
    time.sleep(3)
    return case


def _command(pid):
    try:
        return open(f"/proc/{pid}/cmdline", "rb").read()
    except OSError:
        return b""


CASES = {
    "acp-shared": [shared, lambda: shared(True), lambda: shared(True, "--process-per-session")],
    "acp-private": [apart, lambda: apart(True)],
    "acp-beside": [beside, lambda: beside(True)],
    "acp-beside-desktop": [beside_desktop, lambda: beside_desktop(True)],
    "acp-own": [lambda: own("killed"), lambda: own("killed, then a later message"),
                lambda: own("both alive")],
    "acp-cancel": [cancel],
    "acp-config": [shared_config],
    "acp-reopen": [reopen],
    "acp-environment": [environment],
    "acp-handshake": [handshake],
    "acp-signed-out": [signed_out],
    "acp-login": [login],
    "acp-resume": [resume],
    "acp-busy": [busy],
    "acp-permission": [permission, lambda: permission("accept-edits")],
    "acp-failure": [failure],
    "acp-helper": [helper],
    "acp-left": [lambda: left(True), lambda: left(False)],
}
