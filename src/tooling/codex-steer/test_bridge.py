"""Windows receiver contract tests. All stores and commands are fixtures."""
import hashlib
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

import bridge
import register

SESSION = "01900000-0000-7000-8000-123456789abc"
TURN = "01900000-0001-7000-8000-123456789abc"
MID = "m-0123456789ab"
TEXT = f"[Agent HUD · from DeepSeek Harness · {MID}]\n\n你好 '$(whoami)'"
EVENT = dict(hook_event_name="PostToolUse", session_id=SESSION, turn_id=TURN)


class Receiver(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)
        for module, key, path in [
            (bridge, "SCRIPT", self.root / "a'b" / "bridge.py"),
            (bridge, "CODEX", self.root), (bridge, "HUD", self.root),
            (register, "HOME", self.root),
        ]:
            p = patch.object(module, key, path)
            p.start()
            self.addCleanup(p.stop)
        bridge.SCRIPT.parent.mkdir()
        (self.root / "data").mkdir()
        (self.root / "private/messaging").mkdir(parents=True)
        self.settings = {"agentMessagesSteer": "always"}
        self.msg = dict(id=MID, requestId=MID, kind="send", form="labelled", state="queued",
                        sentAtMs=bridge.uuid7_ms(TURN) + 1, to=dict(client="codex", sessionId=SESSION),
                        fingerprint=hashlib.sha256(TEXT.encode()).hexdigest())
        self.msg["from"] = {"client": "deepseek"}
        self.save()
        self.db = sqlite3.connect(self.root / "queue_1.sqlite")
        self.addCleanup(self.db.close)
        self.db.execute("CREATE TABLE queued_items (id, thread_id, payload_json, queue_order)")
        self.put("ordinary", "human", "Keep this in the queue")
        self.put("peer", "agent-hud:" + MID, TEXT)

    def save(self):
        (self.root / "data/settings.json").write_text(json.dumps({"settings": self.settings}))
        (self.root / "private/messaging/messages.json").write_text(json.dumps({"messages": [self.msg]}))

    def put(self, key, client, text):
        item = {"UserInput": {"content": [{"type": "text", "text": text}], "client_id": client}}
        self.db.execute("INSERT INTO queued_items VALUES(?,?,?,1)", (key, SESSION, json.dumps(item)))
        self.db.commit()

    def test_notice_only_and_bounded_stop(self):
        note = bridge.hook(EVENT)["hookSpecificOutput"]["additionalContext"]
        self.assertIn(bridge.command(TURN, MID), note)
        self.assertIn("a''b", note)
        self.assertNotIn("whoami", note)
        self.assertIsNone(bridge.hook(EVENT))
        stop = dict(EVENT, hook_event_name="Stop")
        self.assertIsNone(bridge.hook(dict(stop, stop_hook_active=True)))
        self.assertEqual(bridge.hook(stop)["decision"], "block")
        self.assertIsNone(bridge.hook(stop))
        self.assertEqual(self.db.execute("SELECT count(*) FROM queued_items").fetchone()[0], 2)

    def test_scope_and_fingerprint(self):
        for changes in [
            {"form": "own"}, {"state": "held"}, {"kind": "start"}, {"from": {"client": "other"}},
            {"sentAtMs": bridge.uuid7_ms(TURN) - 1}, {"fingerprint": "edited"},
            {"to": {"client": "codex", "sessionId": TURN}}, {"requestId": "m-unknown"},
        ]:
            with self.subTest(changes=changes), patch.dict(self.msg, changes):
                self.save()
                self.assertEqual(list(bridge.pending(SESSION, TURN)), [])
        self.msg["from"]["client"] = "antigravity"
        self.save()
        self.assertEqual(list(bridge.pending(SESSION, TURN)), [("peer", MID, TEXT)])
        self.assertIsNone(bridge.hook(dict(EVENT, agent_id="child")))

    def test_preferences(self):
        for changes in [{"agentMessagesSteer": "onOwn"}, {"agentSwitches": {"codex.agents": False}}]:
            with patch.dict(self.settings, changes):
                self.save()
                self.assertIsNone(bridge.hook(EVENT))

    @patch.object(bridge, "acknowledge", return_value=True)
    def test_only_full_read_acknowledges(self, ack):
        cmd = bridge.command(TURN, MID)
        output = bridge.result(TURN, MID, TEXT)
        bridge.hook(dict(EVENT, tool_input={"command": cmd}, tool_response=output[:-3]))
        bridge.hook(dict(EVENT, tool_input={"command": "unrelated"}, tool_response=output))
        ack.assert_not_called()
        bridge.hook(dict(EVENT, tool_input={"command": cmd}, tool_response=output + "\r\n"))
        ack.assert_called_once_with(SESSION, "peer", MID, TEXT)

    @patch.object(bridge, "acknowledge", return_value=False)
    def test_ack_failure_warns_without_stop_loop(self, _):
        event = dict(EVENT, tool_input={"command": bridge.command(TURN, MID)},
                     tool_response=bridge.result(TURN, MID, TEXT))
        self.assertIn("systemMessage", bridge.hook(event))
        self.assertIsNone(bridge.hook(dict(EVENT, hook_event_name="Stop")))

    @patch.object(bridge, "runtime", return_value="codex.exe")
    @patch.object(bridge.subprocess, "CREATE_NO_WINDOW", 0, create=True)
    @patch.object(bridge.subprocess, "Popen")
    @patch.object(bridge, "rpc")
    def test_delete_requires_the_same_submission_and_contents(self, rpc, process, runtime):
        item = {"id": "peer", "clientUserMessageId": "agent-hud:" + MID,
                "input": [{"type": "text", "text": TEXT}]}
        for edit in [{"id": "human"}, {"clientUserMessageId": "human"},
                     {"input": [{"type": "text", "text": "edited"}]}, {"input": []}]:
            with self.subTest(edit=edit):
                rpc.reset_mock()
                rpc.side_effect = [None, None, {"data": [dict(item, **edit)]}]
                self.assertFalse(bridge.acknowledge(SESSION, "peer", MID, TEXT))
                self.assertEqual(rpc.call_count, 3)
        rpc.side_effect = [None, None, {"data": [item]}, {"deleted": True}]
        self.assertTrue(bridge.acknowledge(SESSION, "peer", MID, TEXT))
        self.assertEqual(rpc.call_args.args[2:], (
            "thread/queue/delete", {"threadId": SESSION, "queuedSubmissionId": "peer"}))

    def test_install_remove_preserves_existing_commands(self):
        path = self.root / "hooks.json"
        data = {"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "existing"}]}]}}
        path.write_text(json.dumps(data))
        register.register(True)
        once = path.read_bytes()
        register.register(True)
        self.assertEqual(path.read_bytes(), once)
        register.register(False)
        self.assertEqual(json.loads(path.read_bytes()), data)


if __name__ == "__main__":
    unittest.main()
