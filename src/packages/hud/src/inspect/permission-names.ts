// The names of agents' permission modes, as the web page and the iPhone
// show them (agent-hud remote-page/src/words.ts, `permissionNames`), in
// permission-names.json: by "client:id" where one client names a mode its
// own way, else by id. Not in the string catalog, because one English name
// stands for different words per client ("Accept edits" is worded apart
// for Claude and for Antigravity). Keep the two in step.
import type { Language } from "@agent-hud/ui/format";
import names from "./permission-names.json" with { type: "json" };

const NAMES: Partial<Record<Language, Record<string, string>>> = names;

/** A mode's name in `language`: the web page's word for this client's
 * mode, else for the mode, else the name the agent gives it. */
export function permissionName(
  language: Language,
  client: string,
  level: { id: string; name: string },
) {
  const words = NAMES[language] ?? NAMES.en ?? {};
  return words[`${client}:${level.id}`] ?? words[level.id] ?? level.name;
}
