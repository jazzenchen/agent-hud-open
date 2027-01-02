# Agent integrations

`agent-hud-agents` defines the [client contract](https://agenthud.app/docs/en/developers/agent-integration/). Start with [`Agent` and the registries](src/agent.rs). `ALL` lists clients in Settings order. `ACCOUNTS` lists account providers in collection order. These lists differ because a plan can serve several clients and one client can have multiple account readers.

| Responsibility | Start here |
| --- | --- |
| Detection and session data | Each client or family declares its discovery rules and per-OS sources. [Sessions](src/sessions) and [transcripts](src/transcript) define what readers return, including turns, usage and timeline items. |
| Usage and account access | Readers call the [`Host` interface](src/account/host.rs) for files, credentials, HTTP and native services. [Shared coding plans](src/coding_plans) cover Kimi Code, GLM and OpenCode Go. Tests can supply [`FakeHost`](src/account/fake.rs). |
| Hooks and observers | Client descriptors reference [hook formats](src/hooks/mod.rs), [observer payloads](src/hooks/observer.rs) and [process rules](src/process.rs). The platform verifies the caller and installs supported handlers. |
| Replies and native channels | [Replies](src/replies.rs), [channels](src/channel.rs) and [ACP](src/acp.rs) describe what the client accepts. The [platform](../platform/README.md) owns processes, sockets and delivery. |

## Hook formats

[`PERMISSION_SOURCES`, `COMPLETION_SOURCES` and `HOOK_FLAGS`](src/lib.rs) list the supported formats. A format can exist even if a client needs explicit opt-in or lacks a launcher on the current OS. Check [client hooks](https://agenthud.app/docs/en/agents/hooks/) for installation behavior. Core manages pending requests, expiry, withdrawal and presentation.

## Request API

- `parse_request(source, &payload) -> Result<Option<Request>, String>` normalizes the client source and session identity. Malformed/unsupported questions and tools the client cannot answer here return `Ok(None)`. Unknown clients and invalid top-level payloads return a fixed error.
- `Request` is cloneable and serde round-trippable. `source`, `session_id`, `kind`, `turn_id`, and `requires_user_reviewer` are public. Internal suggestions and original question/plan input survive the round trip, but no request is persisted by this crate.
- `Request::view(id, created_at_ms)` returns the public Approval fields plus questions, original plan, edit preview, suggestions and supported answer capabilities. A question has `id`, `answerKey`, `question`, `header`, `options`, and `multiSelect`.
- `Request::response(&decision)` returns `Ok(None)` when the client should decide. Write **no bytes** and close the callback in this case. Decisions are `allow`, `deny`, `always`, `answer`, `approve_plan`, `keep_planning`, and `leave`. Answers are `{[answerKey]: {selected: string[], custom?: string|null}}`. Hook replies map them back to exact question text and join choices/custom words with `", "`.
- Claude Code, ZCode and the Qoder builds can apply an advertised permanent rule. An `always` suggestion must be an actual advertised, readable `addRules`/`allow` entry. Only Claude Code can approve plans, optionally entering the session's `acceptEdits` mode. Devin's allow/deny reply uses its top-level `decision` shape.

**Codex requires an explicit user reviewer for the exact turn.** `parse_request` sets `requires_user_reviewer`. The platform's [reviewer check](../platform/src/hooks/reviewer.rs) consults the recorded reviewer for that session and turn, then the transcript when needed. An unknown or automatic reviewer leaves the request with the client.

[Copilot CLI](src/copilot/hooks.rs) supports opt-in permission hooks. Its questions and plan approvals stay with the client. [Droid](src/droid/hooks.rs) also defines permission and completion handlers. Antigravity permissions and older DeepSeek web questions use native observers. Legacy `qoderCN` and `qoderWork` source names normalize to the catalog IDs.

## Configuration API

- [`configuration(source, flag)`](src/hooks/configuration.rs) returns a default home-relative path and the applicable events. The platform resolves environment overrides and performs file I/O.
- For JSON settings, [`patch_configuration(source, flag, &current, command)`](src/hooks/patch.rs) updates owned handlers. `None` removes them. Foreign handlers and unrelated settings are preserved. For clients with `text_settings(source)`, use `patch_text`. Windows launch formats have [separate helpers](src/hooks/windows.rs).
- `hook_commands` reports configured handlers. It cannot tell whether a client has loaded them. Ownership depends on the flag and source suffix. The compaction adapter also recognizes the legacy Claude origin command within `PreCompact`.

Completion callbacks can carry a queued message using the client's own [response format](../platform/src/hooks/completion.rs). For Cursor, the `stop` event also supplies `data.usage`. The platform appends those readings to `clients/cursor/turns-<YYYY-MM>.jsonl` under the data directory. The [turn log reader](src/hooks/turn_log.rs) processes new records incrementally.

## Event API

[`parse_event(source, flag, &payload, now_ms)`](src/hooks/events.rs) returns `Result<Option<HookEvent>, String>`. A normalized event contains `source`, `session_id`, `at_ms`, `kind` and `data`. A completion handler can also report a turn entering a running or waiting state as `session-observation`. Some clients supply the first prompt for deriving a title.

Origin events describe the source event and workspace. [Platform attribution](../platform/src/hooks/origins.rs) verifies process ancestry before assigning a host. For CodeBuddy, `enrich_codebuddy_completion` can read a bounded transcript tail supplied by the platform. It stops at a newer user message.

Core's [`HookEvidence`](../core/src/hook_events.rs) overlays session metadata. It cannot create an actionable approval or add usage to the ledger. Cursor usage enters the ledger through the turn log described above.

## TRAE CN session usage

With local TRAE CN sign-in and account collection enabled, the [session reader](src/trae/account/session_records.rs) reads completion metadata from a bounded tail of renderer logs for sessions already known through hooks. It sends up to four completed message IDs per pass, one at a time, in the `session_id` field of `POST https://trae-api-cn.mchost.guru/api/v1/commercial/get_session_usage`. It sends no prompt text or log lines.

The reader checks the returned ID and caches IDs, timestamps and measured input, output, cache read and cache write counts once per message in the HUD's `trae-cn-session-usage.json`. Recent turns fill in first. Failed lookups wait at least five minutes before retrying. Missing counts stay unknown. Subscription credits and their reset date are separate account readings. Verified with Windows TRAE CN IDE fixtures only. The international edition is untested.

## Source and validation

Run the [golden test](tests/golden.rs) from the repository root. It compares request and response envelopes, configuration edits and events with [checked-in fixtures](tests/golden/hook_formats.json) without changing client settings.

```sh
cargo test --locked -p agent-hud-agents --test golden
```

For an intentional format change, regenerate on macOS or Linux with `UPDATE_GOLDEN=1 cargo test --locked -p agent-hud-agents --test golden`. Review the fixture diff and rerun the test with `UPDATE_GOLDEN` unset. A passing fixture test covers the format only. Live installation and delivery need separate checks.
