# Account usage ownership

`platform::accounts` reads accounts independently of transcript ingestion. Each
provider has one non-overlapping background job. Network and child-process waits
do not hold the Runtime mutex. A completed reading updates the shared cache and
wakes the application collector; every native window receives that projection.

The implementation follows the original Swift account readers:

| Provider                   | Existing source                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Read operation                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Claude                     | Installed Claude Code, its current folder and selected additional folders; Claude Code's own usage record in each folder's `.claude.json`; for the current folder, the Claude desktop app's claude.ai sign-in                                                                                                                                                                                                                                                                                                                                             | The usage record while it is under a minute old; else SDK `get_usage`, hooks disabled, `skip_behaviors`, no prompt; signed out or not installed: claude.ai's usage page with the desktop app's sign-in; when every way fails, the record's windows as old as they are (see [Claude Code's usage record](#claude-codes-usage-record))                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Codex                      | Installed Codex, its current home and selected additional homes; each home's newest session logs (`sessions/YYYY/MM/DD`), whose header names the ChatGPT account (`creator_account_id`)                                                                                                                                                                                                                                                                                                                                                                   | `initialize`, `account/rateLimits/read`, `account/read`, no turn; beside it, the rate limits each account's latest call recorded (`token_count`), as of that call: they stand in when the engine has no sign-in (the Codex desktop app, now the ChatGPT app, signs its engine in with its own ChatGPT session and keeps no `auth.json`), and add an account the engine is not signed in to, named by the client it was used in                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Pi / ChatGPT               | Existing, unexpired Pi OAuth home                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Official ChatGPT usage endpoint; no OAuth flow or credential rewrite                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Cursor                     | Read-only Cursor account SQLite database; a sealed sign-in (`cursor-safe-storage:v1:`) opens with Cursor's "Cursor Safe Storage" keychain item, which macOS asks about once (Electron files it under "Cursor Key", older builds under "Cursor")                                                                                                                                                                                                                                                                                                           | Current usage-summary endpoint and billing-cycle reset; for an account merged into SuperGrok (plan `super`), or when the summary is refused, the period Cursor itself shows (`DashboardService/GetCurrentPeriodUsage`): its percentages where it reports them (a merged plan), else the cents spent of each limit (a plan metered in dollars), as Cursor's usage bar works them out; a meter with neither is not shown                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Grok Bot                   | The Bot's cache (`sand-client-persistence`), a matching Cursor sign-in or, with permission on macOS, the Bot's own sign-in                                                                                                                                                                                                                                                                                                                                                                                                                                | Weekly quota from `GetSandUsageStatus`. A matching Cursor sign-in also supplies the account name and optional period spend. Daily tokens still require Cursor's sign-in and are skipped for a merged account.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| DeepSeek                   | Harness settings and versioned credential reference; the key Claude Code (`ANTHROPIC_BASE_URL`) or Codex (`[model_providers.*]` `base_url`) sends to `api.deepseek.com`, and the API key of Pi's `deepseek` provider in `auth.json`, or of a Pi provider whose `models.json` `baseUrl` is on that host (Open #64)                                                                                                                                                                                                                                         | Official API balance endpoint and response currency; each client's own key is its own balance, labelled with the clients that send it, and a key Harness shares with them is read once                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Kimi, GLM, OpenCode Go     | Keys other clients hold: the environment, Claude Code's settings files (as for relays below), OpenCode, Pi, Kimi Code, WorkBuddy                                                                                                                                                                                                                                                                                                                                                                                                                          | Each plan's own usage endpoint                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| MiniMax                    | Plan keys other clients send to MiniMax's own API: `MINIMAX_CODING_API_KEY`, `MINIMAX_API_KEY`, Pi's `MINIMAX_CN_API_KEY`, Claude Code's `ANTHROPIC_BASE_URL`, Codex's `[model_providers.*]`, OpenCode's and Pi's sign-ins; pay-as-you-go keys (`sk-api-`) are left out                                                                                                                                                                                                                                                                                   | `GET /v1/token_plan/remains` on the key's platform (`www.minimax.io`, or `www.minimax.cn` for China), else the older Coding Plan `/v1/api/openplatform/coding_plan/remains`; a key no client places on a platform is tried on the other when the first refuses it. Each model family's 5-hour and weekly windows (percentages first, explicit zero capacity ignored); prompts used of the total where the plan counts them; a key with no active plan (status 2062) shows nothing, with a notice, rather than a failed reading; a `model_remains` answer without verifiable usage fields keeps the reading with a notice (after checking the older endpoint) rather than showing 0% or failing                                                                                                                                                                                                                           |
| Volcengine Ark             | An installed `arkcli`, signed in through its own login; Agent HUD reads none of its credentials                                                                                                                                                                                                                                                                                                                                                                                                                                                           | `arkcli usage plan --format json`, with implicit updates off (`ARKCLI_NO_UPDATE_NOTIFIER=1`): Coding Plan and Agent Plan, personal and team, 5-hour, weekly and monthly windows; a plan the CLI could not read is named in a notice; no model call                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Grok CLI                   | The CLI's own xAI sign-in (`auth.json` in `GROK_HOME`, else `~/.grok`), never refreshed or rewritten; an expired one keeps the last credits until the CLI runs again (it renews its token on every run), and only a missing or refused sign-in counts as signed out                                                                                                                                                                                                                                                                                       | The CLI's billing endpoint (`cli-chat-proxy.grok.com/v1/billing?format=credits`): the share of the period's credits used, on-demand credits of their cap when reported, the plan from `/v1/settings`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| Copilot                    | Once Copilot quota reading is on: the GitHub CLI's sign-in (environment, credential store, `hosts.yml`), then the one GitHub's Copilot clients keep (`github-copilot/apps.json`, older `hosts.json`); a token GitHub refuses gives way to the next                                                                                                                                                                                                                                                                                                        | `copilot_internal/user`; premium requests beyond the plan as an estimated overage in US dollars (US$0.04 each, GitHub's published price)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Hermes / Nous Portal       | Hermes's own Nous Portal sign-in (`auth.json` in `HERMES_HOME`, else `~/.hermes`: `providers.nous`, else the credential pool; else `shared/nous_auth.json`), never refreshed or rewritten, since Nous rotates its refresh tokens and a reused one signs Hermes out; an expired access token is never sent: the reading is transient, so the last credits stay as they were for 10 minutes and then show stale with the reason that Hermes renews its Nous Portal sign-in the next time it runs and the credits update then; no Nous sign-in shows nothing | `GET /api/oauth/account` on the stored portal only when it is `https` on `nousresearch.com` or a subdomain, else `portal.nousresearch.com`: the month's subscription credits used of the grant (resetting at the period end), the top-up credits in US dollars, the plan; a refused token is a sign-out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Antigravity                | CLI status-line reports, running language servers when enabled and the [CLI quota command](#antigravity-accounts) when needed.                                                                                                                                                                                                                                                                                                     | Identified quota callbacks                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Factory Droid              | A Factory API key only: `FACTORY_API_KEY` in the environment, else in `~/.factory/.env` (CodexBar's place for it); Droid's own sign-in and the web app's cookies are never read. No key leaves a notice, not a sign-out; a key Factory refuses (401/403) is signed out                                                                                                                                                                                                                                                                                    | `GET api.factory.ai/api/billing/limits`, as the CLI's `/usage` does: the share used of the five-hour, weekly and monthly windows of the Standard pool and, where reported, the Droid Core pool (a positive `secondsRemaining` sets the reset, else a future `windowEnd`; a window whose end passed reads as reset), and the extra usage balance in US dollars. A plan with no windows there shows a notice. Shapes follow CodexBar's Factory probe (MIT)                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Cline (ClinePass)          | Cline's own sign-in in `providers.json` (`providers.cline.settings`, under `CLINE_DATA_DIR`, else `CLINE_DIR`/`~/.cline` `data/settings`): its browser sign-in's access token, sent as `workos:<token>`, else a saved API key, else `CLINE_API_KEY`; never refreshed or rewritten. An expired token keeps the last reading until Cline runs again; a 401 is a sign-out, a 403 or 404 an account with no plan to read                                                                                                                                      | `api.cline.bot/api/v1/users/me/plan/usage-limits`: the 5-hour, weekly and monthly share used and their resets                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Qoder, Qoder CN, QoderWork | Separate providers (`qoder`, `qoder-cn`, `qoder-work`). Each reads its own local desktop `auth.v1.dat` (`com.qoder.app.stable`, `com.qoder.cn.stable`, `com.qoder.work.stable`) or IDE `User/globalStorage/state.vscdb` (`secret://aicoding.auth.{userInfo,userPlan,creditUsage}`) in read-only mode, never calling `/api/v1/deviceToken/refresh`; `qoder` and `qoder-cn` also accept a sign-in on `qoder.com` or `qoder.com.cn` in Agent HUD's window as fallback                                                                                        | `GET {openapi}/sash/api/v2/me/usage` (`openapi.qoder.sh`, `openapi.qoder.com.cn`, or `dedicatedOpenapi` from `app.json`) with cached `creditUsage` fallback when the local token is refused; a Teams organization package (`orgResourcePackage`) in the same answer is its own `:org-credits` row beside `:credits`, and one marked unavailable is noted only when no personal credits show; web sign-in is the fallback when there is no local sign-in, when the local reading fails, or when local usage switches to `displayMode: "enterprise"`, reading `GET /api/v2/me/usages/big_model_credits` and, only after an enterprise redirect or when that answer shows no personal credits (and has neither an organization package nor folded `shared_quota`), also `GET /api/v1/me/organization-shared-usages/big_model_credits` (`shared_quota.quota_summary`; 403/404 treated as no organization) for `:org-credits` |
| WorkBuddy                  | Read-only local `CodeBuddyExtension/Data/Public/auth/workbuddy-desktop.info` (skipping when `.logged-out` is beside it; `$wbEncrypted` envelopes are opened in memory via `ELECTRON_RUN_AS_NODE=1` on the installed WorkBuddy app without persisting its storage key); else a sign-in on `www.workbuddy.cn` in Agent HUD's window                                                                                                                                                                                                                         | `POST /billing/meter/get-user-resource-summary` (`copilot.tencent.com` for local tokens, `www.workbuddy.cn` for web sign-in): credits and reward credits left of their cycle, the plan, and the reset from the paid, then free, package lists                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| CodeBuddy, CodeBuddy CN    | Separate providers (`codebuddy`, `codebuddy-cn`). Each reads its own IDE `User/globalStorage/state.vscdb` (`secret://...planning-genie.new.accessToken` or `accessTokencn`) in read-only mode                                                                                                                                                                                                                                                                                                                                                             | `/v2/plugin/accounts` for enterprise profile when needed, `POST /v2/billing/meter/get-enterprise-user-usage` for enterprise accounts, and `POST /v2/billing/meter/get-user-resource` (`Response.Data.Accounts`) on `www.codebuddy.ai` (`codebuddy`) or `www.codebuddy.cn` (`codebuddy-cn`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| TRAE, TRAE CN              | Separate providers (`trae`, `trae-cn`). Each reads its own `User/globalStorage/storage.json` (`iCubeAuthInfo`, plain or `ByteCrypto` AES-128-CBC) in read-only mode without ever calling `ExchangeToken`; else a sign-in on `www.trae.ai` (`trae`) or `www.trae.cn` (`trae-cn`) in Agent HUD's window                                                                                                                                                                                                                                                     | Local sign-ins ask `POST /trae/api/v{1,2}/pay/ide_user_ent_usage` (falling back to `user_current_entitlement_list`) on the account's region host (`growsg-normal.trae.ai` / `ug-normal.trae.ai`, `us.trae.ai`, `myvu.trae.ai`, or `api.trae.cn`), enriched by `ide_user_pay_status`; web sign-ins trade the session via `GetUserToken` and ask `user_current_entitlement_list`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ZCode                      | Read-only `~/.zcode/v2/credentials.json` (`ZCODE_DATA_BASE_DIR` or `setting.json` `dataBaseDir`), decrypting `enc:v1:` and `enc:v2:` AES-256-GCM credentials (`zcodejwttoken`, `oauth:*:user_info` and the plan sign-ins) in memory, and the device id in `telemetry-state.json` beside it; the `enc:v2` key is ZCode's own item in the system's credential store (macOS Keychain, Windows Credential Manager)                                                                                                                                            | The coding plans ZCode holds a sign-in for, read as its usage page reads them: `GET /api/monitor/usage/quota/limit` on `open.bigmodel.cn` or `api.z.ai`, with the login's own plan or the BigModel account linked to it, the plan's 5-hour and weekly windows parsed as the `glm` Coding Plan reader parses them. The start plan as well, `GET https://zcode.z.ai/api/v1/zcode-plan/billing/balance?app_version=<version>` with that device id as `X-Device-Mid`, without which the service answers HTTP 400 (and the installed `ZCode.app` bundle version read on macOS, so newer plans and team subscriptions resolve properly): each allowance with the model it is for and its unit, until it ends, as its own account beside a coding plan's. A coding plan that cannot be read, other than by a refused sign-in, gives way to the start plan                                                                       |
| MiniMax Code               | Separate provider (`minimax-code`, distinct from the API-key `minimax` Coding Plan). Read-only `~/.minimax/auth/<env>/<region>/mcode-public/auth.json` and `auth-state.json` (`MINIMAX_DATA_DIR` / `MAVIS_DATA_DIR`), never calling `/oauth2/token`                                                                                                                                                                                                                                                                                                       | `GET /backend/account/token_plan/remains_percent` on `api.minimaxi.com` (or `api.minimax.io` for global sign-ins), the endpoint MiniMax Code's own usage panel reads: the plan's 5-hour and weekly windows, parsed as the `minimax` reader's `model_remains` (a window MiniMax does not limit, status 3, gets no row). Then `GET /v1/api/user/info`, `POST /matrix/api/v1/user/get_user_extra_info`, and `POST /matrix/api/v1/commerce/get_membership_info` on `agent.minimax.cn` (or `agent.minimax.io`): name, plan tier and credit balance. Once the windows are read these three only add to them, and any that fails is left out; without a plan, they are the reading (HTTP 400 from `/v1/api/user/info` is optional). An unrecognized or usage-less plan answer keeps a token-plan account's tier and credits with a notice rather than failing, and leaves a credit-only account's reading without a plan notice |

Each provider states its own facts in its folder under `src/crates/agents/src/`
(`agents::account::Provider`, listed in `agents::ACCOUNTS`): how it is read,
which session sources spend its windows, whether a window a reading leaves out
keeps its last value, which rows a client reports by itself, and the vendor's
status page. A reading that fails says why (`Unread`): the agent signed out,
the reading only missed an answer (offline, a timeout, the service busy or
asking to wait), or anything else.
What a 401 means is the provider's to say.

Everything else is the same for every provider:

- Every provider the user has turned on is read whether or not anything uses
  it here, since a reading is the vendor's own count wherever it was spent:
  every 2 minutes while a turn of a session source that spends it runs, every
  3 minutes otherwise, each plus a random 0–60 s drawn again after every
  reading, so providers and vendors are not asked in step.
- A turn of a source that ended since the last reading is read 5–15 s after
  it ended. A turn that ends meanwhile puts that reading off again, so turns
  that end together are read once; turns that keep ending still wait no
  longer than the interval above. No provider is read twice within 60 s, and
  one reading runs at a time. DeepSeek's balance counts Claude Code, Codex and
  Pi sessions as its own, since they can spend it through a DeepSeek key.
- A reading that only missed an answer, while the last good one is under 10
  minutes old, changes nothing on screen. Any other failure shows at once with
  its reason, and the last reading stays, marked stale.
- A failed reading may bring what the agent itself last recorded
  (`Reading::failure`). It is still that failure in every way above; its
  windows and accounts take the place of the ones shown only where they are
  newer, or not shown yet, and each keeps the time it was read.
- After a failed reading the next try waits 60 s, then twice as long each time,
  up to 15 minutes. A refresh the user asks for, or this computer's work
  finishing, tries at once. A service's `Retry-After` is followed (at most an
  hour), even for a refresh.
- An agent that signed out is told on the island once, at most once a day,
  again after it was signed in in between. The first look after launch only
  notes how things stand. The Mac posts no system notification.
- A vendor status page (Statuspage `summary.json`) is read every five minutes
  in the same one-at-a-time queue, after any account reading that is due, with
  no credential. The agent's quota block shows the page's word only while one
  of the components the provider names is not operational.

The client retains only projected account identity/plan, percentages, reset
times, balances and fixed diagnostics. Authentication tokens, headers, raw responses and
credential documents are never sent to React or included in error messages.
HTTP redirects are disabled. Missing or expired authorization remains explicit;
installation detection does not imply an available quota reader.

The Antigravity loopback client bypasses system proxies and accepts the local
service's self-signed certificate only for a fixed `127.0.0.1` endpoint discovered
from that service's process. External account requests retain normal TLS checks.

The default native launch reads real accounts. Explicit `--demo` skips the real
runtime and all account jobs. Closing Settings or opening a second HUD does not
start another account reader.

MiniMax Code can still read credits if its user profile request returns HTTP 400. In that case the reader omits the profile and uses the workspace and membership responses for the balance.

## TRAE CN session usage

With local TRAE CN sign-in and account collection enabled, the HUD reads
completion metadata from a bounded tail of the client's renderer logs. It
accepts a session only when the HUD already knows it through its hooks. Each
completed turn supplies a message ID. The commercial usage endpoint expects
that ID in its `session_id` field.

The local account reader sends up to four such IDs per pass, one at a time,
to `POST https://trae-api-cn.mchost.guru/api/v1/commercial/get_session_usage`
using the client's local sign-in. It checks the returned ID and records the
input, output, cache read and cache write counts once per message. The HUD
caches IDs, timestamps and counts in its own `trae-cn-session-usage.json`.
It sends no prompt text or log lines. A failed lookup waits at least five
minutes before another attempt.

Recent turns fill in first. A session can appear in the Usage filter before
the service returns any measurements. Missing hooks, older rotated logs or
incomplete responses can leave gaps. The HUD keeps unmeasured values unknown.
Subscription credits and their reset date are separate account readings.

## Grok Bot weekly quota

Without a matching Cursor sign-in, the Bot's local reading can expire after a
day with the app closed. On macOS, turn on **Use Grok Bot's sign-in** in Grok
Bot's quota settings to check the weekly meter while the Bot is closed. It is
off by default and only works with quota reading set to **Everything**.

The reader checks the active personal account in `sand-secrets.json` against
the Bot's account slot. The macOS Keychain may ask to unlock **Grok Bot Safe
Storage**. The reader uses the existing access token only for
`GetSandUsageStatus` at `api2.cursor.sh`. It never opens a refresh token,
renews the session, writes credentials or substitutes Grok CLI usage.

If permission is denied or the token expires, the usual cache rules apply.
After a Keychain refusal, restart Agent HUD to let macOS ask again. A valid
cache retains its original observation time. A temporary server failure
keeps the last reading and respects the server's retry delay.

## Gemini Web usage on Windows

The **Gemini Web** tray menu reads the personal
[Usage page](https://gemini.google.com/usage). Choose **Sign in…**, complete
sign-in and close the window. **Enable usage reading** grants access separately.
**Stop reading usage** removes that consent and clears the restart snapshot.
Use Google's own sign-out controls to end the login. An embedded sign-in that
Google declines cannot be used. No browser profile is imported.

This source has its own WebView2 profile, independent of Muse and Gemini
Desktop. It does not need an open browser or Desktop usage pane. It uses the
same serial worker and 14-second deadline as Muse, so two consecutive timeouts
can delay other collection by up to 28 seconds. No extra timer is installed.

The two rows report current and weekly percentages **used**. Both labels and
their values must be visible in the English or Simplified Chinese page.
Unknown resets stay blank. The timestamp is a local observation adjusted for
any recognized age on the page. It cannot establish when Google's servers
last updated. The site can change or require sign-in again. No account ID is
available from these controls. If you also enable a Desktop reader, the two
sources can describe the same allowance. Do not add them together.

## Personal Muse usage on Windows

The Windows desktop host offers **Meta Muse** in the tray. Choose **Sign in…**,
sign in on the first-party site and close that window. Choose **Enable usage
reading** separately to opt in. Closing a sign-in window alone never enables
background reads. **Stop reading usage** removes the local opt-in, not the site
login. To sign out, use the site's own controls in the sign-in window. The
standard quota level and pace also apply.

This source covers personal muse.ai, not Muse Code or task activity. It uses a
dedicated WebView2 folder under the HUD data directory. It does not import
browser credentials or require a browser extension. The account worker opens
a fresh hidden page under the collection gate. It reads the Settings → General
usage section and closes the page. Other collection waits during a read, with
a 14-second deadline. No chat history or raw page text is included in the
reading. Normal account snapshot and retention rules apply.

The weekly and optional extra bars report percentages used. The extra
remaining-token label is approximate and keeps the displayed unit. A weekly
reset is shown only for a recognized unambiguous date. The current reader
supports Chinese and English usage labels and Chinese reset dates. Site
changes, a sign-in challenge or an unavailable WebView2 profile can prevent
a read. The observation time records a successful local read, not a server
sync. An externally forced WebView2 user-data folder disables the reader.

## Web sign-in

Some quotas are shown only on the vendor's own site: Qoder's model credits,
WorkBuddy's credits and TRAE's usage. A provider states where the user may sign in for one
(`agents::account::WebSignIn`: each site's host, name and page). Nothing about
it starts by itself:

- The block of a detected agent says "Sign in to show the quota" with a button
  per site, and the agent's settings page lists the sites with **Sign in** and
  **Sign out**. Only those buttons open the window.
- The window is Agent HUD's own, on the vendor's page, private (nothing the
  site stores outlives it), limited to `https`, and none of Agent HUD's
  commands answer it (`host/src/web_sign_in.rs`, `foreign`).
- While it is open, each new set of the site's cookies is tried once with the
  provider's own reader, in the collection queue, as the only session that
  reading sees. Once the reader reads the quota with them, the cookies and the
  window's browser identity are kept (`account-credentials/web/<provider>@<host>.json`,
  owner-only), the window closes and the provider is read again. Closing the
  window first keeps nothing.
- The interface is told only where a session is kept (`webSignIn`), never the
  session. Agent HUD never reads a browser's or another app's session for these.
- A site that refuses the kept session makes the reading "signed out": the
  sign-in reminder appears once a day and the block offers the sign-in again.
  **Sign out** forgets the session.

## Quota display

**Settings → General → Usage display** selects **Used** (the default) or
**Remaining**. Percentages, quota bars and rings use that choice across the HUD,
expanded panel, reminders and menu bar. For example, 80% consumed becomes 20%
remaining. The preference is saved locally as `settings.quotaDisplay`.

Risk colors, low-quota alerts, burn rates and stored readings continue to use
the actual consumption. Unknown quota remains unknown, and currency balances
and token counts are unchanged.

## Multiple Codex accounts

In **Settings → Agents → Codex → More Codex accounts**, add the
`CODEX_HOME` directories for accounts already signed in through Codex, one per
line. Absolute paths and `~/` paths are accepted. The current `CODEX_HOME`
(or `~/.codex` when unset) remains included. Clear the list to return to that
default account only. The list is saved locally as `settings.codexHomes`.

The account worker reads the homes sequentially, using the selected
`CODEX_HOME` only for that child process. It resolves duplicate directories and
merges repeated subscription identities, including Pi's ChatGPT sign-in. The
same email in different workspaces remains separate. When Codex leaves the
email or the workspace out of a reading, the home's own `auth.json` (its
tokens' account id and its id token's email) completes them, only where it is
the same sign-in, so one subscription never appears twice. A failed home reports a
notice while successful homes still appear; if every reading fails, the last
reading remains marked stale. Saving a changed list discards readings from the
previous list, including results still in flight.

These additional homes provide subscription quotas. They do not change the
client's active account, install hooks, or add transcript directories to token
statistics.

## Multiple Claude Code accounts

In **Settings → Agents → Claude Code → More Claude Code accounts**, add the
`CLAUDE_CONFIG_DIR` folders for accounts already signed in through Claude Code,
one per line. Absolute paths and `~/` paths are accepted. The current
`CLAUDE_CONFIG_DIR` (or `~/.claude` when unset) remains included. Clear the
list to return to that default account only. The list is saved locally as
`settings.claudeHomes`.

The account worker reads the folders sequentially, running Claude Code's engine
with the selected `CLAUDE_CONFIG_DIR` only for that child process. Claude Code
uses its own sign-in for that folder; Agent HUD reads no credentials. Each
folder's account is the one its `.claude.json` names, and a login that names
none is keyed by its folder. Duplicate folders, including the default one, are
read once, and an account signed in from two folders appears once. A failed
folder reports a notice while the other folders still appear, with the windows
Claude Code last recorded in that folder, marked stale; if every reading fails,
the last reading remains marked stale. The Claude desktop app's sign-in
stands in only for the default folder, never for an added one. Beside a
signed-in folder the desktop app's sign-in is read too, every time, and the
readings are merged by account: the same account shows once, from Claude
Code's reading unless that is only a stale record, and another account shows
as its own. A failure of either way says nothing while the other read the same
account, and a login with no plan limits (an API key, a relay or another
platform) says nothing once the desktop app's account is read: the command
line's own page in Settings → Agents shows where its calls went. Codex does
the same with a home that has no ChatGPT plan beside an account its sessions
recorded. Each account names the clients whose sign-in read it (`readBy`,
by client id: `claude`, `claude-desktop`, `codex`, `codex-desktop`, `pi`,
`antigravity`, `antigravity-ide`, `antigravity-cli`, `cursor`, `grok-bot`);
one account read through several shows once, marked merged in Settings.
Antigravity's language servers say which app runs them (their data folder,
else where they are installed), and its CLI's reports count as the CLI.
While the CLI is not running, the account its saved sign-in names counts as
the CLI's too: only the email in `antigravity-cli/antigravity-oauth-token`
(`id_token_email`), never its tokens. That file is closed for good, and the
language servers are read only on their own route (Antigravity accounts,
below).
Cursor and Grok Bot each check whether the other is signed in to their
account (Grok Bot's slot names Cursor's user): xAI merges a Cursor account
into SuperGrok, and then one account serves both. Saving a changed
list discards readings from the previous list, including results still in
flight.

As with Codex, these folders provide subscription quotas only. They do not
change Claude Code's active account, install hooks, or add transcript folders to
token statistics.

## Claude Code's usage record

Claude Code keeps its last usage answer in its global configuration,
`.claude.json` (in `CLAUDE_CONFIG_DIR` when it is set, else in the home
folder), as `cachedUsageUtilization`: when it was fetched (`fetchedAtMs`), for
which account (`accountUuid`), and the answer itself, the same object
`get_usage` returns as `rate_limits`. Claude Code writes it after each usage
read made with its own sign-in (`/usage`, or the `get_usage` Agent HUD asks
for), at most once a minute, and clears it when it signs out. The Claude
desktop app's engine leaves it alone. Agent HUD reads the record only for the
account the same file names (`oauthAccount.accountUuid`), never one that names
another account or none, and reads no identity field or credential to do so.

- **Under a minute old**, the record is the reading, and Claude Code's engine is
  not started. Claude Code's engine answers `get_usage` from the record itself
  while it is that young, so this is what the engine would answer. A longer
  bound would mostly read back Agent HUD's own previous answer, since Agent
  HUD's readings are what write the record most of the time, and would halve
  how often the quota is really read.
- **When every way fails** (Claude Code signed out, claude.ai's browser check,
  an engine that does not answer), the record's windows stand in, up to 30
  days old, as a failed reading's last windows do: marked stale and read when
  Claude Code read them, with the failure's reason followed by how old they
  are ("Showing Claude Code's own reading from 2h ago"). The failure stays
  what it was, so a signed-out Claude Code is still told on the island to sign
  in again. When the reading was the desktop app's, the record stands in only
  if the desktop app last signed in to the same account (its
  `lastKnownAccountUuid`); another account's record is never shown in its
  place.

Each window gets the id the engine's reading gives it: the session, the week
across models, and a model's week (`seven_day_<family>`, or a `limits[]` entry
of kind `weekly_scoped` naming a model). Windows that are null or unknown,
extra usage, and weeks scoped to a surface rather than a model are left out,
never shown as 0. The plan comes from `oauthAccount` (`organizationType`, then
the rate-limit tier). Reading the record this way follows QuotaView
([third-party notes](third-party.md)).

## Kimi Code's sign-in

Agent HUD leaves token renewal to Kimi Code. It never sends a refresh token or
writes to Kimi Code's credential files. For an expired sign-in in the active
Kimi Code home and region, it asks Kimi Code's local server to read usage via
its internal endpoint `GET /api/v1/oauth/usage`. Kimi Code can renew the
sign-in under its own lock. Agent HUD then reads the credential file again.

Scheduled checks only use a running server. If you refresh manually and no
server is running, Agent HUD can start `kimi web --port 0 --json` for this
request and stop it afterwards. An old sign-in under `~/.kimi` does not
trigger renewal unless you selected that directory with `KIMI_CODE_HOME`.

## Antigravity accounts

In **Settings → Agents → Antigravity → Antigravity CLI accounts**, add the
CLI's `settings.json` files, one per line, then select **Connect**.
**Add default** supplies
`~/.gemini/antigravity-cli/settings.json`. Restart each connected CLI to begin
receiving its account reports. The paths are saved as
`settings.antigravityCliSettings`; they identify CLI settings, not credential
stores or invented profile directories.

On macOS and Windows, **Connect** uses the running Agent HUD executable for
the callback. For Linux setup, see [Build from source](build-from-source.md).
On Windows the official CLI runs
the callback through `cmd /c`. It keeps the built-in status line visible.
The executable must be on a local drive. An active custom renderer or an unsafe
path stops the connection without changing any files. A disabled renderer
stays inactive. On macOS and Linux
the callback can also chain an existing renderer. Clear the list and connect
again to restore the original settings.

Reports arrive as the interactive CLI changes state. They use the same
account refresh schedule as the other providers. An idle CLI may send no
new reports. Rereading an old report preserves its observation time.

The callback retains only email, plan, quota percentages, reset times and the
observation time. It does not retain the callback's workspace, conversation or
transcript fields. Agent HUD matches a CLI account to the language server by
email because the CLI does not report the team. A current CLI window takes
precedence over the server's model-family totals. No login, credential switching,
or model request is needed.

Each reported email appears as a separate account. Switching accounts in a
connected CLI retains the earlier account's latest observation; multiple
connected CLI configurations work the same way. The same email is deduplicated.
Observations older than five minutes, or past their reset, remain visibly stale
until a new reading arrives. With automatic source selection and the language
server enabled, a live reading for the same account replaces an empty or
fully expired CLI report. If some CLI windows are still current, only a new
reading for the same account and bucket can replace an expired window.
Cached reports expire after 30 days. Disconnecting a configuration removes
its readings from the selected sources.
Unknown percentages remain unavailable.

**CLI quota command.** Without a status-line report or usable service reading,
Agent HUD can run [`agy usage --json`](https://antigravity.google/docs/cli/commands/usage/).
The result names no account and appears as
**Antigravity CLI**. It cannot replace a reading tied to a particular email.
The desktop IDE's launcher can also be named `agy`. Only the native CLI is used.
A window with a reset time in 1970 has no known reset.

By default, only an explicit refresh asks the CLI to update its reading. This is a
backend quota refresh. [Google recommends against polling](https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602).
An explicit interval uses `pace::ANTIGRAVITY_USAGE`. The last result and attempt
time are kept in `antigravity-usage.json`. A restart does not retrigger a recent
attempt, a failure retains the last good sample and the usual expiry applies.

Print mode can open Google sign-in on Windows and
[disturb a running turn](../src/tooling/antigravity-takeover/README.md#comparing-1522-and-165).
Only a manual refresh on a CLI known to predate
[1.5.22](https://github.com/google-antigravity/antigravity-cli/releases/tag/1.5.22)
uses `agy -p "/usage" --output-format json`. Scheduled checks on those versions
keep the cached result and its original timestamp. An unknown version uses
the dedicated command. A sign-in error or timeout never retries in print mode.

**Local language server.** The switch under **Settings → Agents → Antigravity**
is independent of the CLI. It is off by default. An existing opt-in survives
migration from the older route setting. Each readable service identifies an
email and, where available, a team. Different native teams remain separate.
A source selected explicitly is read on its own. The merge rules above apply
to automatic selection. The CLI's saved sign-in stays closed.

The verified CLI contract and official references are recorded in
[the Antigravity parity ledger](parity/c02b-antigravity-cursor.md#cli-account-selection-investigation-2026-10-22).

Quota observations and complete per-call usage are persisted in Agent HUD's own
SQLite ledger. The five picker measures use separate facts: the current share
used, the current cycle's sampled burn, output tokens per active reply span,
observed cycle consumption, and the model list-price estimate. Reply spans never
bridge logs or idle gaps over 120 seconds, and a reply rate needs at least 3
calls taking 5 seconds in all; fewer leave it unknown. Currencies remain separate.

Source-reported counts take precedence over inferred token consumption. Unknown
cycle boundaries, model mappings or price entries stay explicitly unavailable.
An initial burn series reports its actual sampling progress rather than a rate.
Until it spans enough time, a window with a known start and length forecasts
from the cycle so far on a straight line (used ÷ time since it started), once
3% of the cycle has gone by; that forecast is labeled as estimated from the
whole window and never raises an alert. Such a window also carries a budget:
the share a steady pace through the cycle would have used by now, and how many
points over or under it the use is (more than 2 either way is ahead or under).
The price catalog is a port of the original app's snapshot; this migration does
not assert that every vendor's current list price has been independently refreshed.

The Statistics window charts the readings kept for each shown window over its
selected range, at most 30 days (`quota_history`): one row per window on a
fixed 0–100% axis in the Used/Remaining choice, thinned by Core to a point or
two per bin. A line never crosses a reset (a fall of 5 points in the used share,
or the current cycle's start) or a stretch with no readings over 20 minutes in
which the share moved; an unchanged share within one window length is joined.

Each provider with subscription tiers lists them in its folder
(`agents/src/<agent>/plans.rs`, gathered by `agents::plans`): the vendor's
current name, the monthly list price in US dollars (monthly billing, before
tax, checked on `plans::CHECKED`), the usage multiple of the base paid tier
where the vendor states one, the spellings its reader reports, and the vendor
whose models the plans sell where that is only one. Seat-priced
tiers, quotes and names that could be more than one tier (a bare Claude `max`
since the October 2026 rename) are not listed and stay unpriced. Each quota
reading keeps the plan it was taken under (`quota_sample.plan`: the tier's id,
else the reported plan; none for readings before the column existed).

The Statistics window's **Plan value** (`plan_value`) shows each signed-in
account of such a provider: its tier and list price, the provider's calls on
this Mac over the last 30 days at API list prices (calls through a relay or a
coding plan left out, and, for a plan that sells one vendor's models, calls to
a model the price catalog lists under another vendor, such as Claude Code on
DeepSeek's API), and that as a multiple of the monthly price, marked "≥"
while logs are still read, when the ledger begins inside the 30 days, or when
some calls are unpriced or priced in another currency. Several accounts of one
provider share its calls, so none of them gets a value. The page prices its own
range by the same rules (`planUse` in the statistics response). Advice appears only
from readings taken under the current tier, for tiers with a stated multiple:
a higher tier when the longest window (a day or more) reached 95% in at least
2 of its last 4 completed cycles, the cheapest that would have held the busiest
to 80%; a lower one when at least 2 such cycles all show their peak (read
within 1/24 of the window before the reset) and every window's busiest use
would have fitted a cheaper tier at 80%.

Existing original history is read without launching or modifying the original
app. Quota samples require exact provider/account/window identities. Transcript
facts require matching source paths, parser codecs, file signatures and completed
retained-history state; business event IDs stay stable for incremental updates.
The original retained history is not described as all-time coverage. Ineligible
files keep their bounded incremental replay and an explicit coverage state.

## Relays

Agents can send their calls through a relay (中转站). The relay reader (`agents::relays`) finds them where Claude Code, Codex and DeepSeek Harness keep the address and key: Claude Code's `ANTHROPIC_BASE_URL` in the `env` of its `settings.json` or `settings.local.json` (in `CLAUDE_CONFIG_DIR`, else `~/.claude`; or Agent HUD's own environment), Codex's `[model_providers.<id>]` `base_url` in `config.toml`, Harness's `llm-deepseek.baseURL` in `settings.yaml` (or `DEEPSEEK_BASE_URL`) with the key it sends there; official and vendor hosts are not relays. A relay is one row per address, whichever clients name it, and is read once with one key (one added by hand, else the first client's). Settings → Relays lists every relay with who uses it, its balance, its switch and its type; an agent's page lists only the relays it uses, with a link to that page.

Who uses a relay is seen, not said: the clients configured with it, then every agent whose calls in the last 30 days were recorded under one of its routes (its host, the Codex providers that point at it, and `openrouter` for `openrouter.ai`).

Nothing is sent to a relay found in a client's configuration until it is switched on (`relayReading`, a list of hosts). Then the key the client already sends that host is sent to the same host, over HTTPS, and nowhere else; Agent HUD keeps no copy of it. A few common templates are tried in turn, each on the relay's own address:

- OpenRouter (`openrouter.ai`): `/api/v1/credits` (credits left), else `/api/v1/key` (the key's remaining limit).
- New API (one-api / new-api), told by its public `/api/status`: `/api/usage/token/` for the account's balance when the site lets the key read it, else the key's remaining quota, in the money the site shows; and its public `/api/pricing`, whose model and group ratios price the calls recorded under that relay's route.
- Sub2API: `/v1/usage`.

A balance becomes one billing row per relay (`vendor` `relay`, `relay` the host, `consumerRoutes` its routes). The snapshot shows it once under each agent that uses it, as that agent's balance (`id` `relay:<agent>:<host>`), and under none when no agent does. A relay's price list prices the calls recorded under any of its routes. A relay no template fits shows a notice and a "Choose type" button. The owner then picks one of the templates for that address, or describes its balance endpoint (custom: a GET path on the relay or an HTTPS address on its host, the JSON path of the balance, a divisor, USD or CNY, and optionally the header the key goes in). The choice is kept by host (`set_relay_kind`), so every client that uses the relay reads it the same way; choosing "find out" forgets it.

A relay's price list may name models its own way. A call's model is matched by its exact name, then without a date, then without a `vendor/` prefix and with dots read as dashes, as long as every such match has the same price.

The balance card estimates spend from calls recorded on this computer. It uses
the relay host in a call's route, a Codex provider ID on Codex calls, or
`openrouter` for `openrouter.ai`. When several clients share a balance,
each copy of that card shows the same combined usage. Choosing a HUD icon
has no effect on which calls count. A call without a recorded route stays
unassigned, even if the client now has a relay configured.

If the same host has different keys or a route belongs to two hosts, the
balance stays visible and its billing routes are empty. The card estimates
cost over 24 hours, 7 days and 30 days only when all the linked calls in the
period can be priced in the balance currency. The daily rate divides that
cost by the number of days. A positive balance and rate give an estimated
depletion date from the time the balance was read. A stale balance has no
depletion date. Output speed uses timed calls or the gaps between calls on
the same linked routes and can be shown even when prices are missing.

A relay can also be added by hand on the Relays page, for any agent: its HTTPS address, its key, and a name if the owner wants one (else the relay's own name or host is shown). It belongs to no agent; who uses it is seen as above. It is kept with the other API credentials, and the chosen types, in the private `account-credentials/relays.json`, read without a separate switch, and the key is never shown back.

## Prices

Settings → Prices lists every model the selected logs used in the last 30 days, with its tokens, its price per million tokens and where that comes from. A price is looked for in this order: the owner's own price for the model on that route, then on every route (`customPrices`); free on this computer (a named model server, or a local host the owner calls one in `localKinds`, or by default a local host whose model has no list price); the relay's own list; the vendor's list times the owner's multiplier for the relay (`relayMultipliers`); the vendor's list through its own API or plan. A change prices every log again.

An API or a plan has one price, the one its own platform sets, and no page chooses another: a vendor with a platform in China and one abroad (DeepSeek, GLM, Kimi, Qwen, MiMo) is priced by the one the client's calls go to (`pricing::PriceRegions`: the endpoint or plan the client is configured with, for DeepSeek also its balance's currency; the international list where that is unknown or a client uses both). Sessions, the price page, the statistics and the phone's usage all ask it. When what it says changes, the logs with calls to the models concerned are priced again (`reprice_moved`).

A price in yuan (a platform's, the owner's own, or that of a relay that shows yuan) is counted in yuan: nothing is converted, and two currencies are never added. A session, a day, a turn, a call and a sub-agent each show one currency, the one their API is priced in (`metering::ListCost`, `currency` on the row, absent for US dollars). Where calls went through APIs priced in both, the one that priced the more tokens is shown, with a "+", and the tooltip gives the other amount (`otherCost`); a free local model is in neither's way. A turn chart offers cost only where every turn is in one currency. Statistics totals list each currency (`amounts`), and the plan value stays in US dollars, as plan prices are. A phone gets a session priced wholly in yuan in `costs`; `listCost` is US dollars there, so a session in both has no cost on the phone.
