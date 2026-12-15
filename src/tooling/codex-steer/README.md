# Read Agent HUD messages during a Codex turn on Windows

This optional receiver lets a running Codex Desktop turn pick up short, labelled messages from Antigravity and DeepSeek Harness when **Steer into a running turn** is set to **Always**. It works with the stock Agent HUD queue. It is experimental and installed separately from the app.

## Install

Use Windows with Python 3.11 or later, Codex Desktop with command hooks and a PowerShell tool, and Agent HUD with its default data paths. Tested with Agent HUD 0.7.10 and the Windows Codex 0.178.0-alpha.5 runtime.

1. Copy `bridge.py` and `register.py` to a permanent directory writable only by your account and administrators. Review both files. Trusting the hook permits the script to run after tools in **all** local Codex sessions. Avoid running trusted scripts directly from a checkout that others can change.
2. In that directory run `python -I -S -B register.py install`. This appends a synchronous command to each of `PostToolUse` and `Stop` in the user's Codex `hooks.json`. It preserves existing entries and grants no trust.
3. Review and approve just those two commands in Codex. Reopen Codex for sessions that already loaded their hooks. Keep both hooks enabled together.
4. In Agent HUD, allow other agents to message Codex and choose **Always**. Send a normal labelled message to a running Codex session. Leave the delivery argument unset. The message may appear briefly in the queue. Look for a PowerShell tool call to `bridge.py read` in the active turn.

To remove the receiver, run `python -I -S -B register.py remove` with the same interpreter from the same folder. Reopen Codex. Remove any associated trust records in Codex. You can also turn off early pickup by changing **Always** or disabling messages to Codex.

The receiver finds Codex through `CODEX_APP_RUNTIME_CLI_PATH`, an optional `runtime.txt` containing the absolute path to a trusted `codex.exe` beside the scripts, or the installed OpenAI.Codex Windows package. Keep the hint file private just like the scripts.

## How it works

- The hooks check the user's HUD settings and journal. They look for a queued, labelled send matching this thread and sent since this turn's UUIDv7 timestamp. They open Codex's `queue_1.sqlite` read-only for matching submissions. A changed fingerprint, an attachment, an unknown format, or a message above 6,000 UTF-8 bytes leaves the item for ordinary queue processing.
- The hook tells the model how to read one message. It never inserts peer text into a developer instruction. The read command uses the shell's own `CODEX_THREAD_ID`. Its JSON output is ordinary tool data. A Stop hook can ask the same turn to continue once. Empty files under `.notices` record identifiers to suppress repeated prompts and are pruned on later notices after a day.
- A matching PostToolUse result must contain the complete output. The receiver checks the submission ID, client ID and text again with `thread/queue/list`, then requests `thread/queue/delete` for that submission alone. It never edits the database or the HUD journal. If the model skips the read, the original submission stays queued.

## Limits

This is cooperative pickup at tool boundaries or just before completion. It cannot interrupt a long tool call. Explicit `delivery: steer` remains unsupported and `list_sessions` still reports `steerable: false`. HUD's journal may continue to show queued after pickup. This tool does not implement native turn receipts or change pass accounting.

A failed acknowledgement can cause repeat delivery. Codex exposes separate list and delete requests. An edit in the interval between them can race with removal. A complete tool result also does not guarantee the model processed it before a cancellation. The hooks add process startup time, use the first 100 items for confirmation and depend on the current local queue format. Disable both hooks if that format changes or in clients without a compatible shell.

## Check

Run `python -B -m unittest discover -s src/tooling/codex-steer -v` from the repository root. The tests use temporary stores and mock the queue mutation. For a manual check, queue an ordinary user message alongside a labelled agent message during a running turn. Confirm that the agent message appears as a tool result in that turn and that the user message stays in the queue. Repeat with a turn about to finish to exercise Stop.
