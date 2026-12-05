// API profiles (`Snapshot.apis`): every balance read with a key, whichever
// agent's configuration the key was found in, and every relay. A key is
// never part of one: `id` is the fingerprint its reader gave the account.
// `set_api_profile {id, name?, mergedInto?}` renames one (null: its own
// name), merges it into an account or another profile of the same vendor
// the person knows to be the same, or sets it apart again (null).

export interface ApiProfile {
  id: string;
  /** The reader whose account it is ("deepseek"), or "relay". */
  vendor: string;
  /** A relay's address. */
  host?: string;
  /** Its own name: the account's label and who uses it. */
  name: string;
  /** The name the person gave it. */
  renamed: string | null;
  state: "read" | "unread" | "needsConsent" | "noBalance";
  reason: string | null;
  balance: { label: string; amount: number; currency: string } | null;
  /** The agents whose configuration uses it, by id. */
  usedBy: string[];
  /** The account or profile the person merged it into: that one's figures
   * are the ones shown, and its `usedBy` names these agents too. */
  mergedInto: string | null;
  /** Another account of the same vendor with the same balance now: perhaps
   * the same account, for the person to say. */
  sameAs: { id: string; name: string } | null;
}
