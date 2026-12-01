// What must not reach Gemini unseen: words that look like a credential or point into a `.private/` folder. Everything
// put to the page goes to Google, so another agent's message that matches is held until the person decides.
const RULES = [
  ["private-key", /-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----/],
  ["aws-access-key", /\b(?:AKIA|ASIA)[0-9A-Z]{16}\b/],
  [
    "github-token",
    /\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{40,})\b/,
  ],
  ["anthropic-key", /\bsk-ant-[A-Za-z0-9_-]{20,}/],
  ["openai-key", /\bsk-(?:proj-|svcacct-|admin-)?[A-Za-z0-9_-]{20,}/],
  ["google-api-key", /\bAIza[0-9A-Za-z_-]{35}\b/],
  ["slack-token", /\bxox[abprs]-[A-Za-z0-9-]{10,}/],
  ["jwt", /\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}/],
  [
    "secret-assignment",
    /\b(?:api[_-]?key|secret|token|passw(?:or)?d|private[_-]?key|access[_-]?key|client[_-]?secret)\b["']?\s*[:=]\s*["']?[^\s"',;]{12,}/i,
  ],
  ["private-folder", /(?:^|[\s"'`(=:/])\.private\//],
];

/** A match shown without its secret: its kind and the start of it. */
const masked = (text) =>
  text.length <= 8 ? "…" : text.slice(0, 6) + "…(" + (text.length - 6) + ")";

/** What in `text` looks sensitive: each rule that matched, once, with the match masked. */
export function scan(text) {
  if (typeof text !== "string" || !text) return [];
  const findings = [];
  for (const [rule, pattern] of RULES) {
    const match = pattern.exec(text);
    if (match) findings.push({ rule, excerpt: masked(match[0].trim()) });
  }
  return findings;
}
