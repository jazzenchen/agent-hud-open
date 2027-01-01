# External coordinator (experimental)
An assistant outside the supported coding clients may coordinate existing
sessions through the local app channel. It does not acquire an existing
Claude Code or Codex identity, and does not need a model API key.

In the local Agent HUD Settings, open **Agents** and find the **External
coordinator** section. Turn on **Enable agent messaging**, then choose specific
sessions and a coordinator name and click **Grant selected sessions**.
The native host generates a random bearer token valid for 30 minutes.
Issuing a grant replaces the old grant. Revoke it in Settings at any time.
The grant is held in memory and is lost when the app closes.

Use an application that you trust on the same computer. The token is a
credential; do not put it into a chat, tool log, command-line argument,
repository, or web page. Do not expose the local app channel to a network.
The local OS account is the trust boundary; this is not remote authentication.

A client can launch the installed engine with `--app-channel` and exchange
newline-delimited JSON requests over stdin/stdout. A coordinator uses a new
explicit `coordinator_call` method, not the normal agent caller metadata
path. Each request passes its grant in `params.token`. The following examples
omit the real token:

```json
{"id":1,"method":"coordinator_call","params":{"token":"<private token>","name":"list_sessions","arguments":{}}}
```

```json
{"id":2,"method":"coordinator_call","params":{"token":"<private token>","name":"send_message","arguments":{"to":"<granted session ID>","text":"Review the test failure and report back.","request_id":"<new UUID>"}}}
```

Reuse the same UUID only when retrying an uncertain send of the same text to
the same session. A receipt means the request was accepted or held; it does
not prove the target completed its work. A queued receipt has
`delivered: false` until the recipient takes it; do not retry it blindly.

```json
{"id":3,"method":"coordinator_call","params":{"token":"<private token>","name":"get_message","arguments":{"id":"<message receipt ID>","again":true}}}
```

The target must explicitly send a reply using the existing agent-message
reply mechanism (`reply_message`). The host retains it for the coordinator to
read in `reply.replies`. The former experimental `get_replies` request name
is accepted as an alias of `get_message`, with the new receipt response. Owner
settings still govern which coding clients accept messages and whether replies
are requested. No session creation, steering, approval, model changes,
permission changes, archive/restore, unrelated transcripts or other session
IDs are granted. Custom bridge sessions are excluded; coordinator calls always use the grant-scoped messaging journal.

Revocation and grant replacement serialize with in-flight coordinator requests.
Once revocation is acknowledged, the old token cannot submit another message,
list sessions, or retrieve replies (including replies that arrive later).
Expiry also denies new calls and refuses a read if the lease expires during it.
A later grant has a distinct identity and cannot read receipts from an old grant.

Revocation, replacement, and the host's periodic expiry check attempt to withdraw
pending messages belonging to that grant from Agent HUD's own queues and
supported client queues. Expiry cleanup is periodic, not instantaneous. A
message that has already been accepted into a client-owned queue (for example
Codex), has begun executing, or cannot be confirmed withdrawn may still run.
Revocation cannot undo work already performed, and closing or crashing the app
does not guarantee pending messages are removed. The Settings revoke result
distinguishes confirmed withdrawals from outstanding uncertain deliveries;
if cleanup cannot be checked, it says so. Do not treat revocation as an
emergency stop for an already-authorized coding session.

Native app integration and delivery need end-to-end Windows testing before
this experimental feature is distributed.
