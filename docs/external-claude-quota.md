# External local Claude quota records (version 1)

Choose **Settings → Quota → Claude → Source → External local quota file**.
This source is exclusive. Missing, invalid, stale or blocked records never
cause a query using Claude's sign-in, cookie, keychain or CLI. Other quota
sources and agents are unaffected. When switching from an existing source,
allow a network request that was already in flight to settle before trusting
the new source. The external producer must enforce its own network policy.

Selecting this source saves the existing `quotaReading.claude = "off"`
setting together with `quotaSource.claude = "external-file"` in a single
settings write. The new reader makes an exception only for the explicitly
selected local file. Version 0.7.23 does not know the new source, but it
recognizes Off and does not execute an authenticated quota reader. On
downgrade the quota may therefore be unavailable. Switching back to an
ordinary source leaves quota reading Off; explicitly enable the desired
quota reading level in Settings to resume that source. Other providers'
settings are not changed. If the settings cannot be saved, switching
sources fails rather than reporting success.

Write the record atomically to `external-claude-quota.json` in the data
directory used by the target Agent HUD instance. If `AGENTHUD_DATA_DIR` is
set, use that directory (each instance can have its own). Otherwise use
Agent HUD's resolved default data directory, normally:

- macOS: `~/Library/Application Support/app.agenthud.mac`
- Windows: `~/.agenthud/data` (under the Windows user profile)
- Linux: `$XDG_DATA_HOME/app.agenthud.linux`, or
  `~/.local/share/app.agenthud.linux` if `XDG_DATA_HOME` is unset.

An earlier build's data directory may still be in use until Agent HUD
migrates it. Use the actual directory of the target instance; there is no
lookup in another instance's directory or a shared home-directory record.
The directory and file should be private to the user, and a temporary file
in the same directory should be renamed over the previous record.
Example (fictional values):

```json
{
  "version": 1,
  "account_key": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "plan": "pro",
  "observed_at": "2026-12-25T12:00:00Z",
  "status": "ok",
  "limits": {
    "five_hour": {"utilization": 12.5, "resets_at": "2026-12-25T15:00:00Z"},
    "seven_day": {"utilization": 22, "resets_at": "2026-12-31T11:00:00Z"}
  }
}
```

* `account_key` is a stable opaque 64-character lowercase hex identifier.
  Use a different key when the account or workspace changes. Do not include
  the actual account identifier, email, tokens, prompts, or credentials.
* `plan` is optional: pro, max, max_5x, max_20x, team, enterprise.
* `observed_at` is the actual successful observation time (RFC 3339).
  Do not update it when a failed request retries or a file is copied.
* `status`: ok after a valid observation; stale if refresh is blocked or the
  source is unavailable. If no observation exists, leave the file absent.
* `limits`: five_hour and/or seven_day, and optional seven_day_opus,
  seven_day_sonnet, seven_day_haiku, seven_day_fable, seven_day_mythos.
  Each window provides percent consumed (0–100) and RFC 3339 reset time.
  Unknown fields and versions are rejected.
* Reports older than 15 minutes, or past a reported reset, are stale. Reports
  from the future, 30 days old, or larger than 16 KiB are refused.
  Never invent a quota or a reset time from token totals. The observation
  ages even between refreshes; a new record replaces the previous record's
  account and listed windows, including if it is marked stale.

Public service status is distinct from authenticated quota access.
This source will not install hooks, change credentials, issue prompts or
enable an external service. The producer must use an authorised client.
