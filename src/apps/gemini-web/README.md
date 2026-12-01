# Agent HUD · Gemini Web

Gemini on the web (gemini.google.com) as one of Agent HUD's clients: other agents can message or start a Gemini
conversation in Chrome, and `agent_hud` JSON action blocks Gemini outputs run silently through the local bridge.
Its sessions show in Agent HUD like any other client's (`gemini-web:<conversation id>`), from the turn records the
bridge writes.

## How it works

```
Gemini conversation (gemini.google.com)
  │ content script: reads the page, writes the prompt, offers asks on its panel
  ▼
extension worker ── Chrome native messaging (app.agenthud.gemini_web, this extension's id only)
  ▼
bridge (Node, ~/.agenthud/gemini-web/bridge)
  ├─ Agent HUD's mailbox in its hook channel, as an observer: observers/, prompts/gemini-web--<id>/, calls/<pid>/
  ├─ turn records in ~/.agenthud/gemini-web/turns (agents::gemini_web, read as a hook-only client's sessions)
  └─ Agent HUD's relay (`Agent HUD --mcp`) for list_sessions, list_models, send_message and start_session
```

- **Messages in.** Agent HUD leaves a message for a conversation in its mailbox. The bridge takes it once the
  conversation is open, Gemini is not answering, the prompt box is empty and the person has not typed for 8 seconds,
  and the page puts it to Gemini as the next prompt. Words that look like a credential, or that point into a
  `.private/` folder, are held on the panel until the person shows, sends or drops them: everything put to the page
  goes to Google.
- **Asks out.** Gemini writes `{"agent_hud": "<tool>", …}` alone in a code block (see [GEM.md](GEM.md)). Only answers
  Gemini gives while the page is open are read, so history never acts again. Parsed action blocks run silently through
  the bridge and return their results to the page; click the Chrome extension toolbar icon anytime to toggle the status
  panel. The bridge notes the calling conversation in `calls/<pid>/` before each call, so Agent HUD names it as the
  sender.
- **One Chrome profile.** Each Chrome profile with the extension runs a bridge of its own. One at a time is
  active (a lock in `~/.agenthud/gemini-web`), and only for the profile served: the first to connect. A bridge of any
  other profile takes no message and records no turn, and its panel says so. The profile served changes only while no
  bridge runs, so no two profiles ever hand over a message on its way: quit Chrome, run
  `node src/apps/gemini-web/install.mjs --reset-profile`, then open Gemini in the profile to serve first. The reset
  refuses while a message handed in the profile served has not settled; `--force` resets anyway, and it ends as failed.
- **Privacy.** The panel writes the home folder as `~` in what it inserts, and a `start_session` folder goes to Agent
  HUD as written: it names its start folders that way. Records keep a reply's words only for a turn another agent's
  message began (for the paper plane back), at most 40,000 characters.

## Install

1. Run a build of Agent HUD from this branch (it knows the `gemini-web` client), with Settings → Agents → "Let agents
   message each other" on.
2. `node src/apps/gemini-web/install.mjs` (`--dry-run` to see what it writes, `--app <executable>` for another
   Agent HUD, `--uninstall` to remove it).
3. `chrome://extensions` → Developer mode → Load unpacked → `~/.agenthud/gemini-web/extension`.
4. Open gemini.google.com (tip: Chrome "Install page as app" creates a dedicated PWA window that Agent HUD reuses
   automatically; click the extension icon to toggle its floating panel). Optionally create the Gem in GEM.md or copy
   the sanitized setup templates from Settings → Agents → Gemini Web.

Re-run the installer after moving or upgrading Node: the launcher names the Node that installed it.

## Checks

`pnpm run test:gemini-web` runs the bridge's and the page script's tests. The page's selectors live in
`extension/page.js` alone, checked on gemini.google.com on 2026-11-28; when Gemini changes its page, that file changes.
