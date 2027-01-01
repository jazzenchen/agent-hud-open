// Which marks on a dock a flight's end may name. A flight names the clients
// that sent and received (Core's `flights.rs` writes each end as
// `Party.client`), while the dock names each mark by its artwork key: some
// clients have two keys that draw one picture (TRAE and TRAE CN, CodeBuddy and
// CodeBuddy CN, Qoder and Qoder CN). A flight from an agent's own client must
// reach the mark that client is drawn as, not a bubble beside the dock.
import {
  ORIGINAL_ARTWORK_FILES,
  agentArtwork,
  agentArtworkKey,
} from "../agent-artwork.ts";

/** A file without the dark variant's suffix, which the mark holds: TRAE CN's
 * dark mark is the same mark. */
const base = (file: string) => file.replace(/-dark$/, "");

/** The vendors' files, read by name: the table itself is keyed by vendor. */
const FILES: Readonly<Record<string, string>> = ORIGINAL_ARTWORK_FILES;

/** Every mark key a flight end may be drawn as, its own key first and no key
 * twice. A key with no artwork of its own keeps only itself. Its own key
 * always comes first, so a dock that draws `trae` and `trae-cn` as two marks
 * sends each end to its own mark and never to the other's. */
export function markKeys(source: string): string[] {
  const key = agentArtworkKey(source);
  const own = agentArtwork(source);
  if (!own) return [key];
  const file = base(own.file);
  const shared = Object.keys(FILES)
    .filter((vendor) => FILES[vendor] === file)
    .map((vendor) => agentArtworkKey(vendor));
  return [...new Set([key, ...shared])];
}
