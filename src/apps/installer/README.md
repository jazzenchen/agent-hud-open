# @agenthud/install

Install or update [Agent HUD](https://agenthud.app) with Node.js 20 or later. Run the command on the computer where your coding agents run.

```sh
npx @agenthud/install
```

By default the installer selects the highest [release version](https://github.com/jazzenchen/agent-hud-open/releases) with both a matching desktop package and `SHA256SUMS`. Prereleases are eligible. Pin a release with `--release` when you need a specific version. Installation stops if the checksum is missing for the selected file or the digest does not match.

| System | What it installs |
| --- | --- |
| macOS 14 or later, Apple silicon or Intel | `Agent HUD.app` in `/Applications`, after checking its Developer ID signature. Agent HUD then updates itself. |
| Windows, x64 or Arm64 | Runs the x64 setup program on both architectures. Use the wizard to choose a folder and whether to launch the app. |
| Linux, x86_64 | `~/Applications/Agent-HUD.AppImage`. Some systems need FUSE 2 (`libfuse2`) to run AppImages. |

The Windows and Linux builds are unsigned. Linux is in preview. On those systems, run `npx @agenthud/install` again to update. See the [installation guide](https://agenthud.app/docs/en/getting-started/install/) for manual downloads and verification.

## Options

| Option | Effect |
| --- | --- |
| `--release <version>` | Select an exact desktop version. The leading `v` is optional. |
| `--dir <folder>` | Install into this folder on macOS or Linux, such as `~/Applications` when you can't write to `/Applications`. |
| `--no-open` | Skip the automatic launch on macOS and Linux. Windows uses the wizard's launch option. |
| `-v`, `--version` | Print the installer version. |
| `-h`, `--help` | Show the available options. |

Keep the executable at a stable path. Starting another copy can redirect managed hooks to that copy and require a new review in the client.

If GitHub rate-limits the requests, the installer can read `GITHUB_TOKEN` from your environment.

On macOS, you can also install with `brew install --cask jazzenchen/tap/agent-hud`.

## License

[Apache-2.0](https://github.com/jazzenchen/agent-hud-open/blob/main/LICENSE)
