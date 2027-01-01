# Grok in Agent HUD

In **Settings → Agents → Grok**, one switch controls **Grok Build** and **Grok CLI**. They keep separate conversations. **Automatic** uses the client that owns a conversation. When both clients are available, choose **Grok Build** or **Grok CLI** when starting a session. The CLI is the default. Choosing just one client in settings limits delivery to that client. **Grok Bot** has its own settings, history and account.

## Grok CLI

Sign in with the Grok CLI. Agent HUD adds its hooks and MCP tools when it detects the CLI. Start a Grok CLI session from Agent HUD for full control from the computer or phone. In an agent, use `list_sessions` to check the available projects and the delivery status of a conversation. Use `list_models` to see the models and reasoning levels in the local catalog.

- **Managed conversations.** Agent HUD uses [`grok agent stdio` (ACP)](https://docs.grok.com/build/cli/headless-scripting). It can start a session, resume it, send pictures, queue follow-ups, add instructions to the current turn and stop it. Tool approval, questions and plan reviews appear in Agent HUD. Questions and plans always need a decision.
- **During a turn.** In the desktop workbench, press Enter to queue a follow-up or choose **Steer now** to send text to the active CLI turn. A queued message can be edited, withdrawn or steered while it is still in Agent HUD. Steering does not resolve a pending approval. The CLI reads the new instruction when it can continue.
- **Open terminals.** During a verified terminal turn the [Stop hook](https://docs.grok.com/build/features/hooks) can pass on a follow-up. The terminal keeps control of its own prompts, permissions and running tools. An interactive iTerm session can report its pane through origin hooks outside tmux.
- **Resuming from history.** When the terminal hook is unavailable, Agent HUD can resume a saved main session over ACP in its original project. The terminal can stay open. Both processes append to the same history, which Agent HUD reads. Each keeps its own context, so the next prompt in one process may miss a reply from the other.

Grok CLI uses `GROK_HOME` or `~/.grok`. The managed integration was exercised with CLI 1.0.122 on macOS. External terminal hooks are available on macOS and Linux.

## Agents Window

[Cursor became the Grok Build desktop app](https://forum.cursor.com/t/cursor-is-now-grok-build/179623/1). On a computer with Grok Build, the Grok page includes the original profile’s quota and messaging switch. A computer with only the earlier Cursor app keeps its Cursor settings. The IDE and Agents Window share a profile. Migrated conversations keep their original `cursor:` IDs and appear once.

On macOS, open Grok Build so its local agent host is running. In Agent HUD choose **New session → Grok → Grok Build** and select a project. Leave **Auto** selected to let Build choose a model. Selecting a specific model reveals the options Build offers for it, including reasoning effort, context window, Fast and Thinking. Some combinations are unavailable. Build flags options that can increase cost.

You can change the same options before sending the next message in an existing local Build session. Changes take effect when you send. Agent HUD reads the session’s selection from Build and keeps it on later messages until you change it or select **Auto**. Grok CLI supplies its own models and options.

Agent HUD creates a local session through the host’s socket, sends the first message and returns the native session ID. A successful start requires the host to acknowledge the turn. Follow-ups use the same session. In MCP, use `list_sessions` with `{"client":"grok-build"}` and send to the returned ID.

This uses the app’s internal local service, tested with Grok Build 3.37.9. Its classic Agents Window sidebar did not automatically list sessions created this way. Open them in Agent HUD to read replies and continue. Agent HUD reads the matching exported transcript when present, or the session’s ordered prompt history from the local host. It does not write to the app’s database.

The **Let other agents message Grok Build** switch retains the original profile’s choice. Conversations serviced by the [Agents Window stop hook](https://docs.grok.com/build/agents-window/hooks) can take a follow-up when a turn ends. The IDE applies its loop limit. [Prompt links](https://docs.grok.com/build/agents-window/reference/deeplinks) require confirmation. For images, live steering or cancellation, start a managed Grok CLI conversation.

### What the SDK can resume

Grok Build publishes its [TypeScript SDK](https://docs.grok.com/build/agents-window/sdk/typescript) as `@cursor/sdk`. In a local test with version 1.7.0, `Agent.list` and `Agent.resume` found a session created by the SDK in another process. The default SQLite store lives in the project's `sdk-agent-store`. Native Agents Window and CLI IDs did not resolve. With real CLI transcripts in the same project and home directory, both the default and JSONL SDK stores resumed their own agents only.

The separate [Agent SDK](https://docs.grok.com/build/agents-window/agent-sdk) serves agents written as projects. With `@grok/agent-sdk` 0.8.10, a local test server returned an empty session list and reported `session_not_found` for native Build and CLI IDs.

Agent HUD uses the local agent host and IDE hooks for Build and the [Rust ACP SDK](https://agentclientprotocol.com/libraries/rust) to talk to the CLI. Neither integration requires an SDK server or a new account.
