"""Run the macOS shared_codex_bidirectional_fixture with an isolated local model.

From the repository root, run python3 src/tooling/codex-sharing.py /path/to/codex
with aiohttp and zstd installed. No account, desktop instance or real model is used.
The Rust test uses a test-only launchctl key.
"""
import asyncio
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import aiohttp
from aiohttp import web


def test_binary():
    build = subprocess.check_output([
        "cargo", "test", "--locked", "--lib", "-p", "agent-hud-platform",
        "--no-run", "--message-format=json",
    ], text=True)
    return next(
        obj["executable"] for obj in map(json.loads, build.splitlines())
        if obj.get("executable") and obj["target"]["name"] == "agent_hud_platform"
    )


async def exercise(root, codex, fixture):
    home = root / ".codex"
    home.mkdir()
    socket = home / "app-server-control/app-server-control.sock"
    socket.parent.mkdir()
    env = dict(HOME=str(root), CODEX_HOME=str(home), PATH=os.environ["PATH"],
               HUD_SHARED_CODEX_FIXTURE=str(root), LANG="en_US.UTF-8",
               HTTP_PROXY="http://127.0.0.1:1", HTTPS_PROXY="http://127.0.0.1:1",
               NO_PROXY="localhost,127.0.0.1")
    first, second, after = "DESKTOP_FIRST", "HUD_SHARE_SECOND", "DESKTOP_AFTER_EXIT"
    seen = {name: asyncio.Event() for name in (first, second, after)}
    release = asyncio.Event()

    async def model(request):
        body = await request.read()
        if request.headers.get("Content-Encoding") == "zstd" and body.startswith(b"\x28\xb5\x2f\xfd"):
            body = subprocess.check_output(["zstd", "-dc"], input=body)
        mark = next(name for name in (after, second, first) if name.encode() in body)
        stream = web.StreamResponse(headers={"Content-Type": "text/event-stream"})
        await stream.prepare(request)

        async def emit(kind, **params):
            data = json.dumps({"type": kind, **params})
            await stream.write(f"event: {kind}\ndata: {data}\n\n".encode())

        try:
            await emit("response.created", response={"id": mark, "status": "in_progress"})
            seen[mark].set()
            if mark != after:
                await release.wait()
            item = {"id": "msg" + mark, "type": "message", "role": "assistant",
                    "content": [{"type": "output_text", "text": "ok"}]}
            await emit("response.output_item.done", item=item, output_index=0)
            await emit("response.completed", response={"id": mark, "status": "completed", "output": [item]})
        except ConnectionError:
            pass  # Expected for the two interrupted turns.
        return stream

    api = web.Application(client_max_size=16 * 1024 * 1024)
    api.router.add_post("/v1/responses", model)
    runner = web.AppRunner(api, access_log=None)
    await runner.setup()
    await web.TCPSite(runner, "127.0.0.1", 0).start()
    (home / "config.toml").write_text(f'''model_provider = "fixture"
model = "gpt-5.4"
check_for_update_on_startup = false
[analytics]
enabled = false
[model_providers.fixture]
name = "Local fixture"
base_url = "http://127.0.0.1:{runner.addresses[0][1]}/v1"
wire_api = "responses"
''')
    server = await asyncio.create_subprocess_exec(
        codex, "app-server", "--listen", "unix://" + str(socket), cwd=root, env=env,
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    hud = None
    try:
        while not socket.exists():
            assert server.returncode is None
            await asyncio.sleep(.05)
        async with aiohttp.ClientSession(connector=aiohttp.UnixConnector(path=str(socket))) as client:
            ws = await client.ws_connect("ws://localhost/rpc", max_msg_size=16 * 1024 * 1024)
            seq = 0

            async def rpc(method, **params):
                nonlocal seq
                seq += 1
                await ws.send_json(dict(method=method, params=params, id=seq))
                while True:
                    answer = await ws.receive_json()
                    if answer.get("id") == seq and "method" not in answer:
                        assert "error" not in answer, answer.get("error")
                        return answer["result"]

            def words(text):
                return [dict(type="text", text=text, text_elements=[])]

            await rpc("initialize", clientInfo=dict(name="desktop_fixture", version="1"),
                      capabilities=dict(experimentalApi=True))
            await ws.send_json({"method": "initialized"})
            thread = (await rpc("thread/start", cwd=str(root), sandbox="read-only",
                                approvalPolicy="on-request"))["thread"]["id"]
            turn = (await rpc("turn/start", threadId=thread, input=words(first)))["turn"]["id"]
            await seen[first].wait()
            (root / "initial.json").write_text(json.dumps(dict(thread=thread, turn=turn)))
            hud = await asyncio.create_subprocess_exec(
                fixture, "--ignored", "--nocapture", "shared_codex_bidirectional_fixture",
                cwd=root, env=env,
            )
            while not (root / "second.json").exists():
                assert hud.returncode is None, "HUD exited before the second turn"
                await asyncio.sleep(.05)
            await seen[second].wait()
            turns = await rpc("thread/turns/list", threadId=thread, limit=1)
            assert turns["data"][0]["status"] == "interrupted"
            other = json.loads((root / "second.json").read_text())
            steered = await rpc("turn/steer", threadId=other["thread"],
                                expectedTurnId=other["turn"], input=words("Desktop correction"))
            assert steered["turnId"] == other["turn"]
            await rpc("turn/interrupt", threadId=other["thread"], turnId=other["turn"])
            assert await hud.wait() == 0
            release.set()
            final = (await rpc("turn/start", threadId=thread, input=words(after)))["turn"]["id"]
            while True:
                msg = await ws.receive_json()
                if msg.get("method") == "turn/completed" and msg["params"]["turn"]["id"] == final:
                    assert msg["params"]["turn"]["status"] == "completed"
                    print("Both clients controlled turns. Desktop completed a turn after HUD exit.")
                    break
    finally:
        release.set()
        for proc in (hud, server):
            if proc and proc.returncode is None:
                proc.terminate()
                await proc.wait()
        await runner.cleanup()


if __name__ == "__main__":
    binary = test_binary()
    executable = sys.argv[1] if len(sys.argv) > 1 else shutil.which("codex")
    with tempfile.TemporaryDirectory(dir="/private/tmp", prefix="hud-codex-") as folder:
        asyncio.run(asyncio.wait_for(exercise(Path(folder), executable, binary), 90))
