# Documentation

For setup and day-to-day use, start with the [user guide](https://agenthud.app/docs/en/) or [中文文档](https://agenthud.app/docs/zh/). This directory covers development and the behavior of the open build. [Build from source](build-from-source.md) explains which features the desktop release adds.

## Build and contribute

- [Development](development.md) · [Build from source](build-from-source.md) · [Contributing](../CONTRIBUTING.md)
- [Platform architecture](platform-architecture.md) · [Platform builds](platform-builds.md) · [Tao patch](tao-panel-patch.md)
- [Desktop installer](../src/apps/installer/README.md) · [Performance measurements](performance.md)
- [Parity ledger](parity/README.md) · [Shared test fixtures](../src/fixtures/parity/README.md)

## Follow a request through the application

- [Agent integration contract](agent-contract.md) and [client adapters](../src/crates/agents/README.md) describe the data supplied by a client.
- [Accounts](accounts.md), [client hooks](client-hooks.md) and [session data](session-data.md) cover collection and configuration.
- [Platform adapters](../src/crates/platform/README.md) and the [desktop host](../src/crates/host/README.md) handle operating system access and windows.
- [MCP server](../src/apps/mcp/README.md) and [agent messages](agent-messages.md) cover tool discovery, delivery and replies.
- [Local network](local-network.md) documents the phone protocol and the different settings in the open build and the desktop release.

## Extend Agent HUD

- [Pi agent example](../examples/pi-agent/README.md) · [Event hooks](standard-hooks.md)
- [Page inspector extension](../src/apps/browser-extension/README.md) · [ChatGPT, Gemini and Meta Muse extensions](../README.md#browser-extensions)
- [HUD artwork](../src/packages/hud/src/assets/README.md) · [Antigravity compatibility tests](../src/tooling/antigravity-takeover/README.md)

## About the project

[Roadmap](roadmap.md) · [Common questions](common-questions.md) · [Your data](data.md) · [Community](community.md)

## License

[Apache-2.0](../LICENSE). Interface components, provider artwork and Clawd's sprites keep their own notices. See [third-party sources](third-party.md).
