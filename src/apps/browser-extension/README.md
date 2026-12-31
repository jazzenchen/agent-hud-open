# Agent HUD page inspector

Use this Chrome extension to put a selected element or part of the visible tab into an Agent HUD draft. Review the draft before sending it to a session. For integration with ChatGPT, Gemini or Meta Muse conversations, see the [three agent extensions](../../../README.md#browser-extensions).

## Connect the inspector

1. On macOS or Linux, open the Chromium browser you intend to use so its profile directory exists. Keep Agent HUD running and enable **Settings → Experimental → Inspector → Browser extension**.
2. Install the [Chrome Web Store extension](https://chromewebstore.google.com/detail/agent-hud/eaihfcfnoaafgcggajlbegjnfjinkckk). To develop locally, open `chrome://extensions`, enable **Developer mode**, choose **Load unpacked** and select this directory.
3. Open an ordinary web page. Click the toolbar button or use a shortcut assigned at `chrome://extensions/shortcuts`. Click to select an element, drag to select an area or press Esc to cancel. Chrome blocks injection on internal pages and the Web Store. A failed injection briefly displays a × on the toolbar button.
4. Check the draft in the inspector. A selection opens it even when **Show after each copy** is off.

A selection includes a cropped image, page title and URL. For an element it can also include its selector, HTML, text and computed styles. Check for private content before sharing.

## Native messaging and packaging

The [desktop host](../../crates/host/src/inspect/hosts.rs) manages `app.agenthud.inspect.json` in supported browsers' `NativeMessagingHosts` folders while the integration is enabled. Chrome starts the executable named in that manifest. Its [browser relay](../../crates/host/src/inspect/browser.rs) forwards selections to the running inspector over a separate local channel. The Windows adapter does not register this host.

| Build | Allowed extension ID |
| --- | --- |
| Unpacked, derived from the key in `manifest.json` | `iihocfnohlhbepcckimekpoioandkpkl` |
| Chrome Web Store | `eaihfcfnoaafgcggajlbegjnfjinkckk` |

Run `pnpm run pack:browser-extension` from the repository root for the store archive. The [packager](../../tooling/pack-browser-extension.mjs) omits the development key from the packaged manifest. Keep it in the source manifest so the unpacked ID stays stable.
