"""Register or remove just the two Windows inbox commands. Never grant trust."""
import json
import os
from pathlib import Path
import sys

HOME = Path(os.environ.get("CODEX_HOME") or Path.home() / ".codex")
SCRIPT = Path(__file__).resolve().with_name("bridge.py")
EVENTS = ("PostToolUse", "Stop")


def quote(value):
    return "'" + str(value).replace("'", "''") + "'"


def entry():
    return {
        "type": "command",
        "command": "true",
        "commandWindows": f"& {quote(sys.executable)} -I -S -B {quote(SCRIPT)} hook",
        "timeout": 12,
    }


def update(data, install):
    hooks = data.setdefault("hooks", {})
    own = {"hooks": [entry()]}
    for name in EVENTS:
        groups = hooks.setdefault(name, [])
        if install:
            if own not in groups:
                groups.append(own)
        elif own in groups:
            groups.remove(own)
            if not groups:
                del hooks[name]


def register(install):
    path = HOME / "hooks.json"
    original = path.read_bytes() if path.exists() else None
    data = json.loads(original) if original is not None else {}
    before = json.dumps(data)
    update(data, install)
    if json.dumps(data) == before:
        return
    pending = path.with_name("hooks.json.agent-hud-inbox.new")
    with pending.open("x", encoding="utf-8", newline="\n") as out:
        print(json.dumps(data, ensure_ascii=False, indent=2), file=out)
    try:
        if (path.read_bytes() if path.exists() else None) != original:
            raise RuntimeError("hooks.json changed. Retry after the other writer finishes.")
        pending.replace(path)
    finally:
        pending.unlink(missing_ok=True)


if __name__ == "__main__":
    if os.name != "nt" or sys.argv[1:] not in (["install"], ["remove"]) or not SCRIPT.is_file():
        sys.exit("Windows only. Use register.py install or register.py remove beside bridge.py.")
    register(sys.argv[1] == "install")
    if sys.argv[1] == "install":
        print("Review the PostToolUse and Stop commands in Codex, then reopen the session.")
        print(entry()["commandWindows"])
