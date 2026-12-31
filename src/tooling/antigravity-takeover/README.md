# Antigravity startup takeover

This test harness measures how starting a second `agy` affects an existing conversation ([antigravity-cli issue 1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)). It tests CLI commands, hooks and the `agy acp` server with a local model stub. Agent HUD does not run the harness at startup.

## Run a case

Run from the repository root with Docker, Bash, `curl` and Python 3. Supply a version followed by one or more case names. With no arguments the script still selects 1.5.21 and attempts every case. For the newer comparison, see [1.5.22 and 1.6.5](#comparing-1522-and-165).

```sh
src/tooling/antigravity-takeover/run.sh 1.6.5 live commands usage
src/tooling/antigravity-takeover/run.sh 1.6.5 acp-shared acp-beside
```

[CLI cases](run.py) include `live`, `second-stays`, `background`, `tool`, `interactive`, `interrupted`, `commands`, `usage` and `nested`. The separate `usage` case runs `agy usage --json`. The `commands` case includes `agy -p /usage`.

For `acp-helper` and `acp-left`, set `AGY_TAKEOVER_HELPER` to the absolute path of a Linux build of the [ACP helper](../../apps/acp) matching the container architecture. Set `AGY_TAKEOVER_ARCH` to `amd64` or `arm64` to override the Docker server's architecture. Check the output for `not run` and `did not run` before interpreting any [ACP results](acp.py).

The [launcher](run.sh) pulls the container image and caches the Linux CLI after verifying the archive against GitHub's digest. It writes request bodies, hook calls, conversations and logs under `$AGY_TAKEOVER_DIR/out/<version>/`. The default working directory is `${TMPDIR:-/tmp}/antigravity-takeover`.

## What keeps it apart from a real Antigravity

- `agy` runs only in a container with no network and no capabilities. It sees the program and this folder, both read-only,
  and the evidence folder. `run.sh` checks for a network and for home folders first, and stops if it finds either.
- Each case has a home of its own (`HOME`, `GEMINI_CLI_HOME`), gone with the container, and a made-up API key
  (`modelProvider: "gemini"`, `GEMINI_API_KEY`, `GOOGLE_GEMINI_BASE_URL`), which goes to `fake_gemini.py` on loopback.

## Reading the results

In the tables, A owns the original conversation. The endpoint identifies the requesting process by its socket. Counts exclude requests made before the second `agy` started, except in `nested`.

On early CLI versions, [the prototype guard](prototype_guard.py) could stop the second process's model call at `PreInvocation`. By then, `agy` had already written a restart notice into the conversation's `messages` folder. A could read that notice and issue another call. The `message` variant added an `errorMessage` step. The `retract` variant also stopped A's next call.

The `commands` results depended on whether each command exited before recovery. In `nested` the fake model followed the notice deliberately, so the result demonstrates a possible sequence of events without measuring its frequency.

With `run.sh 1.5.18` and `run.sh 1.5.21` on 2026-12-01 (Linux arm64), in every case where A was in a turn, the guard moved the
extra model request from the second `agy` to A.

## `agy acp`

`acp.py` speaks the protocol to the server as a client would (one JSON-RPC message a line) and says, after each step, what was
done to a conversation another `agy` has in a turn (`harm`): restart notices in its folder, steps added to it, and model
requests for it that the server sent.

| Case | What it shows |
| --- | --- |
| `acp-shared` | In the command line's folder: nothing is touched while the server starts and answers `initialize`. Its first `session/new` resumes the other conversation, alive or not, also with `--process-per-session`. |
| `acp-private` | With `--gemini-dir` and `--app-data-dir` of its own: nothing of the person's folder changes. |
| `acp-beside` | With `--app-data-dir` alone, in the person's Gemini folder: nothing of the command line's folder changes, and nothing else outside its own. This is how Agent HUD runs it (`agents::antigravity::acp`). |
| `acp-beside-desktop` | The same, with the conversation in a turn in the desktop app's folder (`antigravity`) of that Gemini folder, step by step: the server opens its database at `session/new`, and neither lists, resumes nor writes a notice to it; a later message in a server started anew (`session/resume` and `session/prompt` of its own session) opens nothing there; `session/resume` of the desktop's is `-32002`. |
| `acp-own` | Two servers on one application folder of Agent HUD's own. The first killed in a turn: the next one resumes that turn at its first `session/new`, or `session/resume` of another session, and calls the model once for it. Both alive: the second does the same to the first's running turn. |
| `acp-cancel` | `session/cancel` ends a turn at once (`cancelled`), and with it the command the turn waits for and one it sent to the background; `session/close` does the same. A turn a killed server left, resumed by the next one, goes no further once it is opened and cancelled, after the one model call. |
| `acp-left` | Agent HUD's helper killed in a turn, and the next helper. Left to itself, the next server resumes the turn at its first session and calls the model once for it. Told first to open the left session, cancel it and close it, as Agent HUD does, no model call leaves for it and nothing is added to it. Needs the helper, as `acp-helper`. |
| `acp-config` | At its first `session/new` in a new application folder the server adds `plugins.swarm = {"enabled": true}` to the Gemini folder's shared `config/config.json`, where there is no entry for it; one that is there, on or off, is left, and nothing is written at a later start. `--include-default-customizations=false` does not stop it. |
| `acp-reopen` | A session opened again in the same server is told nothing. In a server started anew, `session/resume` and `session/load` add the restart notice to it each time, with the next prompt and not as a model call of its own. |
| `acp-environment` | Neither `GEMINI_HOME` nor `GEMINI_CLI_HOME` moves its data. |
| `acp-handshake` | What `initialize` and `session/new` say, how long they take, how much is written, and that `yolo` and `auto_edit` are no modes. |
| `acp-signed-out` | With no key and no sign-in: `session/new` is `-32000`, and `authenticate` with no browser `-32603`. |
| `acp-login` | `agy acp --login`, before anyone signs in, reads the conversations in the desktop app's folder of the home's Gemini folder and keeps a summary of each in its own application folder, whatever `--gemini-dir` says; with another `HOME` it reads none. |
| `acp-resume` | `session/resume` and `session/load` open a terminal's idle conversation. A server that has it open does not see the terminal's later turns and writes over them, also after `session/close`. |
| `acp-busy` | A conversation in another `agy`'s turn is opened like any other; a second prompt in a turn of the server's own joins it. |
| `acp-permission` | A command and a file are asked for with `session/request_permission` (allow or deny, once). `ask_question` comes as words in the chat and the turn's end. |
| `acp-failure` | A model call that fails ends the turn with `end_turn`, after `⚠ agent executor error:` in the chat. |
| `acp-helper` | Agent HUD's own helper (`src/apps/acp`) with the server: a start, its permission request, a later message, how each turn ended and what a failed one said last, a second helper kept out by the folder's lock, a session the server does not have, a server older than is asked for, and one with no sign-in. |

With `run.sh 1.5.22` and `run.sh 1.5.24` on 2026-12-05 (Linux arm64; `acp-helper` on amd64, emulated) every case gave the same
on both, but for the error codes of an unknown session. 1.5.24 no longer resumed anything in the first table's cases (`live`,
`second-stays`, `interrupted`, `commands`); its changelog says it kept doing so in its servers.

### Comparing 1.5.22 and 1.6.5

Repeated these cases on 2026-12-29 with the Linux arm64 binaries and an arm64 build of the ACP helper.
Here a request means a call to the container's fake model. The checks used no personal account.

| Case | 1.5.22 | 1.6.5 |
| --- | --- | --- |
| `live` without a guard | A second process called the model for the running conversation. | No such request in any of the four guard cases, including three consecutive starts with the bare hook. |
| `commands` | `models` and `-p /usage` left notices that reached the original process's next model request. | No restart notice or extra request from `models`, `-p /usage` or `--version`. |
| `usage` | `usage --json` logged one resume. No restart notice or extra model request was observed. | No resume, restart notice or extra model request. |
| `acp-shared` | First `session/new` caused one request for the other conversation. | Zero, including both interrupted cases. |
| `acp-own` | A second server restarted a turn in the same folder, even with both servers alive. | Zero requests for the first turn across the three cases. |
| `acp-left` | One extra request without the halt, zero with it. | Zero in both cases. |
| `acp-busy` | Explicitly resuming and prompting a busy terminal session caused one request and a restart notice. | Same. The new prompt did not answer during the observation. |
| `acp-resume` | A server with a session open missed the terminal's later turn, even after close and resume. | Same. |
| `acp-beside`, `acp-helper` | No extra request for the terminal's conversation. | Same. |

The `usage` case checks whether a quota read disturbs a turn. The test
container has a local model and no subscription. The query exited with
code 2 in both runs, so these runs cannot verify a subscriber's quota.

For both versions, the helper started a session, surfaced a command approval and continued the same conversation.
A second helper on the same folder was refused before any model request. Keep the dedicated application folder,
single-owner lock and refusal to resume an open terminal session. On macOS with 1.6.5 and a loopback fake
model, alternating CLI → fresh helper process → CLI → fresh helper process on the same conversation preserved
all four prompt markers. The helper held the presence lock until each turn ended.
