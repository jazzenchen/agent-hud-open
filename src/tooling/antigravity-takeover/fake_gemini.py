"""A made-up Gemini endpoint on loopback. It writes one line per request to a
log: when, which process sent it (found by its socket in /proc), which
conversation it carries (by the marker its prompt holds) and what it answers.

What it answers is set by markers in the prompt, so a run is the same every
time:
  [hold]        sends nothing until the file HOLD_RELEASE exists
  [tool:CMD]    one `run_command` call for CMD, which goes to the background
                after half a second ([wait:CMD] waits for 10 s), then, once its result is in
                the request, a plain answer
  [nest]        a model that does as the restart notice says: it starts another
                `agy -p`, and starts it again whenever its newest input is the
                notice, at most NEST_CAP times over all conversations
  [sub]         one `invoke_subagent` call, then a plain answer; with
                [sub:ask] the helper asks a question, with [sub:run] it runs
                a command
  [ask]         one `ask_question` call, then a plain answer
  [write:PATH]  one `write_file` call for PATH, then a plain answer
  [fail:CODE]   the HTTP error CODE, every time, in place of an answer
Anything else gets a plain answer.
"""
import json
import os
import re
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOG = os.environ["FAKE_LOG"]
BODIES = os.environ.get("FAKE_BODIES")
RELEASE = os.environ.get("HOLD_RELEASE", "/work/release")
NEST_CAP = int(os.environ.get("NEST_CAP", "12"))
NOTICE = "stopped due to server restart"
lock = threading.Lock()
count = 0
nested = 0


def sender(port):
    """The process whose socket is at `port`, and its command line."""
    try:
        inode = None
        for table in ("/proc/net/tcp", "/proc/net/tcp6"):
            for line in open(table).readlines()[1:]:
                part = line.split()
                if int(part[1].rsplit(":", 1)[1], 16) == port and part[9] != "0":
                    if int(part[2].rsplit(":", 1)[1], 16) == PORT:
                        inode = part[9]
        for pid in filter(str.isdigit, os.listdir("/proc")):
            try:
                for fd in os.listdir(f"/proc/{pid}/fd"):
                    if os.readlink(f"/proc/{pid}/fd/{fd}") == f"socket:[{inode}]":
                        return int(pid)
            except OSError:
                continue
    except OSError:
        pass
    return None


def record(entry):
    entry["at"] = round(time.time(), 3)
    with lock, open(LOG, "a") as out:
        out.write(json.dumps(entry) + "\n")


def texts(body):
    for content in body.get("contents") or []:
        for part in content.get("parts") or []:
            yield content.get("role"), part


def answer(body, model):
    """The parts to answer with, and whether to hold first."""
    parts = list(texts(body))
    said = [p.get("text", "") for role, p in parts if "text" in p]
    everything = "\n".join(said)
    asked = [t for t in said if re.search(r"\[(hold|tool:|wait:|sub|ask|write:)", t)]
    results = [p for _, p in parts if "functionResponse" in p]
    newest = json.dumps((body.get("contents") or [{}])[-1])
    global nested
    if "[nest]" in everything and body.get("tools") and (NOTICE in newest or "[nest]" in newest):
        with lock:
            allowed = nested < NEST_CAP
            nested += allowed
        if allowed:
            args = {"CommandLine": "sleep 6; /opt/agy -p 'small job [mark-n]'",
                    "WaitMsBeforeAsync": 10000, "toolSummary": "ask another agy"}
            return [{"functionCall": {"name": "run_command", "args": args}}], False
    calls = [p for _, p in parts if "functionCall" in p]
    hold = bool(asked and "[hold]" in asked[-1])
    tool = re.search(r"\[(tool|wait):([^\]]+)\]", asked[-1]) if asked else None
    if tool and not calls and body.get("tools"):
        args = {"CommandLine": tool.group(2),
                "WaitMsBeforeAsync": 500 if tool.group(1) == "tool" else 10000,
                "toolSummary": "run it"}
        return [{"functionCall": {"name": "run_command", "args": args}}], hold
    sub = re.search(r"\[sub(:[a-z]+)?\]", asked[-1]) if asked else None
    if sub and not calls and body.get("tools"):
        # [sub:ask] and [sub:run] have the helper ask a question or run a command.
        does = {":ask": "[ask]", ":run": "[wait:echo child]"}.get(sub.group(1), "")
        args = {"Subagents": [{"Prompt": f"say hello {does} [child]", "Role": "helper", "TypeName": "self"}],
                "toolSummary": "ask a helper"}
        return [{"functionCall": {"name": "invoke_subagent", "args": args}}], hold
    if asked and "[ask]" in asked[-1] and not calls and body.get("tools"):
        args = {"questions": [{"question": "Which one?", "options": ["red", "blue"]}]}
        return [{"functionCall": {"name": "ask_question", "args": args}}], hold
    write = re.search(r"\[write:([^\]]+)\]", asked[-1]) if asked else None
    if write and not calls and body.get("tools"):
        args = {"Path": write.group(1), "Content": "written by the fake endpoint\n"}
        return [{"functionCall": {"name": "write_file", "args": args}}], hold
    return [{"text": f"answer {len(results)} from the fake endpoint"}], hold and not results


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_GET(self):
        record({"get": self.path, "pid": sender(self.client_address[1])})
        self.reply(b'{"models":[]}', "application/json")

    def reply(self, data, kind):
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        global count
        pid = sender(self.client_address[1])
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b""
        if self.headers.get("Transfer-Encoding") == "chunked":
            while True:
                size = int(self.rfile.readline().strip() or b"0", 16)
                if not size:
                    self.rfile.readline()
                    break
                raw += self.rfile.read(size)
                self.rfile.readline()
        with lock:
            count += 1
            number = count
        try:
            body = json.loads(raw)
        except ValueError:
            body = {}
        everything = json.dumps(body.get("contents") or [])
        marks = sorted(set(re.findall(r"\[(mark-[a-z0-9-]+)\]", everything)))
        if BODIES:
            with open(f"{BODIES}/{number:03}.json", "w") as out:
                json.dump({"path": self.path, "body": body}, out, indent=1)
        parts, hold = answer(body, self.path)
        newest = json.dumps((body.get("contents") or [{}])[-1])
        fail = re.search(r"\[fail:(\d+)\]", newest)
        if fail and "countTokens" not in self.path:
            record({"n": number, "pid": pid, "path": self.path.split("?")[0], "marks": marks,
                    "failed": int(fail.group(1))})
            error = {"error": {"code": int(fail.group(1)), "status": "FAILED_PRECONDITION",
                               "message": "made-up failure from the fake endpoint"}}
            data = json.dumps(error).encode()
            self.send_response(int(fail.group(1)))
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        record({"n": number, "pid": pid, "path": self.path.split("?")[0], "marks": marks,
                "notice": NOTICE in everything,
                "contents": len(body.get("contents") or []), "tools": len(body.get("tools") or []),
                "hold": hold, "answer": [next(iter(p)) for p in parts]})
        if "countTokens" in self.path:
            return self.reply(b'{"totalTokens": 10}', "application/json")
        if hold:
            until = time.time() + 600
            while not os.path.exists(RELEASE) and time.time() < until:
                time.sleep(0.2)
        chunk = {"candidates": [{"content": {"role": "model", "parts": parts},
                                 "finishReason": "STOP", "index": 0}],
                 "usageMetadata": {"promptTokenCount": 10, "candidatesTokenCount": 5,
                                   "totalTokenCount": 15},
                 "modelVersion": "fake", "responseId": f"fake-{number}"}
        try:
            if "stream" in self.path:
                self.reply(b"data: " + json.dumps(chunk).encode() + b"\r\n\r\n", "text/event-stream")
            else:
                self.reply(json.dumps(chunk).encode(), "application/json")
        except OSError:
            record({"n": number, "gone": True})


PORT = int(sys.argv[1])
ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
