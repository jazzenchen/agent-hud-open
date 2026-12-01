# Antigravity startup takeover

Shows, without an account, what a starting `agy` does to a conversation another `agy` is running
([antigravity-cli 1884](https://github.com/google-antigravity/antigravity-cli/issues/1884)), and what a hook can and cannot
stop. It is for measuring only: nothing here is part of Agent HUD.

```sh
src/tooling/antigravity-takeover/run.sh 1.5.21        # every case
src/tooling/antigravity-takeover/run.sh 1.5.18 live   # one: live, second-stays, background, tool,
                                                      # interactive, interrupted, commands, nested
```

It needs Docker, `curl` and Python 3. The first run of a version downloads Google's Linux build of it from GitHub, checks it
against GitHub's digest, and keeps it in `$AGY_TAKEOVER_DIR` (a temporary folder by default). The evidence of each case goes to
`out/<version>/` there: the endpoint's requests with their bodies, the hook calls, the conversation files and `agy`'s logs.

## What keeps it apart from a real Antigravity

- `agy` runs only in a container with no network and no capabilities. It sees the program and this folder, both read-only,
  and the evidence folder. `run.sh` checks for a network and for home folders first, and stops if it finds either.
- Each case has a home of its own (`HOME`, `GEMINI_CLI_HOME`), gone with the container, and a made-up API key
  (`modelProvider: "gemini"`, `GEMINI_API_KEY`, `GOOGLE_GEMINI_BASE_URL`), which goes to `fake_gemini.py` on loopback.

## Reading the results

A is the `agy` whose conversation it is; the other one is started for something else. The endpoint finds which process sent a
request by its socket. Requests from before the second `agy` started are not in the counts, except in `nested`.

`prototype_guard.py` is a `PreInvocation` hook that ends a model call for a conversation another live `agy` runs. It stops the
second `agy`'s call, but the conversation can still get one: `agy` puts its restart notice in the conversation's `messages`
folder before any hook runs, and A, in a turn, then reads it and calls the model itself. Its variants show what else was tried:
`message` (an `errorMessage` step) and `retract` (ending A's own next call as well).

`commands` varies from run to run: each command races to exit against its own recovery. `nested` has a fake model that does
what the notice says, so it shows what can happen, not how often.

With `run.sh 1.5.18` and `run.sh 1.5.21` on 2026-12-01 (Linux arm64), in every case where A was in a turn, the guard moved the
extra model request from the second `agy` to A.
