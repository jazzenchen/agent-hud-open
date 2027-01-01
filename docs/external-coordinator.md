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
not prove the target completed its work.

```json
{"id":3,"method":"coordinator_call","params":{"token":"<private token>","name":"get_replies","arguments":{"id":"<message receipt ID>","again":true}}}
```

The target must explicitly send a reply using the existing agent-message
reply mechanism. The host retains it for the coordinator to read. Owner
settings still govern which coding clients accept messages and whether replies
are requested. No session creation, steering, approval, model changes,
permission changes, archive/restore, unrelated transcripts or other session
IDs are granted. Revocation stops new requests; it does not unsend a delivered
message or cancel work already requested.

Native app integration and delivery need end-to-end Windows testing before
this experimental feature is distributed.
