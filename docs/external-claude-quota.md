# External local Claude quota records (version 1)

## When the choice takes effect

Choose **Settings → Agents → Claude → Quota → Source → External local quota file**.
With the defaults (full reading, every three minutes), Agent HUD can start a
Claude quota read before the source menu appears. Saving a source or reading
level waits for any active read and its follow-up requests to finish.
**Exclusivity starts when the save succeeds.** Missing, invalid, stale or
blocked records then never cause a quota query using Claude's sign-in,
cookie, keychain or CLI. The external producer controls its own network use.

Selecting this source saves the existing `quotaReading.claude = "off"`
setting together with `quotaSource.claude = "external-file"` in a single
settings write. The new reader makes an exception only for the explicitly
selected local file. Version 0.7.23 does not know the new source, but it
recognizes Off and does not execute an authenticated quota reader. On
downgrade the quota may therefore be unavailable. Switching back to an
ordinary source leaves quota reading Off. Explicitly enable the desired
reading level to resume that source. Other providers keep their settings.
If the write fails, the previous settings remain in effect.

## Before the first launch

To avoid an initial authenticated quota read, quit all Agent HUD instances
and prepare `settings.json` in the target data directory described below
**before starting Agent HUD**. For a new directory with no preferences to
migrate, the complete minimal file is

```json
{
  "settings": {
    "quotaSource": { "claude": "external-file" },
    "quotaReading": { "claude": "off" }
  },
  "providers": {}
}
```

For an existing installation, back up the file and merge only the two
`claude` values into their respective maps. Preserve all other settings
and the top-level `providers` map. Creating a new file skips importing old
preferences. Verify the JSON and replace the file atomically before launch.
Agent HUD reads the local record when Claude is enabled and either detected
or configured with a home. It does not restore external readings from the
general restart cache.

## Record location and format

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
  Agent HUD shows the reported plan, windows and percentage history.
  The key cannot identify a local login, so local session shares, usage
  costs, model totals and plan value are not attributed to this account.
* `plan` is optional. Accepted values are pro, max, max_5x, max_20x, team
  and enterprise. Omit the field when the plan is unknown.
* `observed_at` is the actual successful observation time (RFC 3339).
  Do not update it when a failed request retries or a file is copied.
* `status`: ok after a valid observation; stale if refresh is blocked or the
  source is unavailable. If no observation exists, leave the file absent.
* `limits`: five_hour and/or seven_day, and optional seven_day_opus,
  seven_day_sonnet, seven_day_haiku, seven_day_fable, seven_day_mythos.
  Each window provides percent consumed (0–100) and RFC 3339 reset time.
  The record, limits and windows must be JSON objects. Unknown fields,
  duplicate fields, unsupported plans and unknown versions are rejected.
* The whole record becomes stale at 15 minutes or at the first reported
  reset, whichever comes first. Reports from the future, at least 30 days
  old, or larger than 16 KiB are refused.
  Never invent a quota or a reset time from token totals. The observation
  ages even between refreshes; a new record replaces the previous record's
  account and listed windows, including if it is marked stale.

Public service status is distinct from authenticated quota access.
This source will not install hooks, change credentials, issue prompts or
enable an external service. The producer must use an authorised client.
