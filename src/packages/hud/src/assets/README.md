# Agent HUD artwork

[`agent-artwork.ts`](../agent-artwork.ts) maps provider names and aliases to the 32 PNGs in this directory. It also selects dark variants and identifies marks that use the foreground color.

## Provider marks

The original assets come from `agent-hud-native-open/Sources/AgentHUDDesktop/Resources/`.

The 22 original provider PNGs are the exact files named by the original desktop
`Components/AgentLogo.swift` artwork map, including the OpenCode and Qoder dark
variants. Codex and ChatGPT share `chatgpt.png`. In the original renderer,
ChatGPT's mark is tinted `#10a37f`; Grok, Cursor, Kimi, Pi, GitHub Copilot, Hermes
and ZCode are template images tinted to their foreground. The source bitmaps
are preserved here without applying those rendering transformations.

Nine marks were added later, unchanged from LobeHub's
`@lobehub/icons-static-png` 2.6.0 (MIT, the notice in `LobeIcons-LICENSE.txt`):
`gemini.png` (`light/gemini-color.png`), `minimax.png` (`light/minimax-color.png`), `ark.png` (Volcengine's mark, for
Volcengine Ark, `light/volcengine-color.png`), `cline.png`, `roo-code.png` and
`goose.png` (their `light/` marks), `kilocode.png` (`light/kilocode.png`),
`xiaomimimo.png` (`light/xiaomimimo.png`, for MiMo Code) and `trae.png`
(`light/trae.png`, for TRAE and TRAE CN). All but Gemini’s, MiniMax’s and Volcengine’s
are single-colour and are tinted to the foreground, as the original Grok and
Cursor marks are.

`teleagent.png` is TeleAgent's own app icon, as its contributor sent it in
agent-hud-open#69, scaled from 640 to 320 pixels.

## Bot artwork and licensing

[The Clawd sprite loader](../bots/clawd-sheet.ts) reads `clawd-sprites.json`.
It contains Anthropic's artwork copied unchanged from Claude for macOS
2.37337.1's Clawd Quest sprite table. Copyright Anthropic PBC, all rights
reserved; this artwork is **not covered by this repository's license**. See
the Clawd entry in the copied `THIRD_PARTY_NOTICES.txt` for its original source
and extraction details. The [bot renderer](../bots/bot-renderer.ts) draws the other original bots procedurally.

Provider marks retain their respective owners' branding. The original
LobeHub icon notice and full MIT text are preserved in
[`LobeIcons-LICENSE.txt`](LobeIcons-LICENSE.txt). [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt) is also retained verbatim as
the upstream attribution record; its code-parser notices describe the
original application and do not imply that all of those parsers are used by
this UI package.
