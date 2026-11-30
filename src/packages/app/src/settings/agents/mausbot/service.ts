import { invoke, isTauri } from "@tauri-apps/api/core";

export const defaultUrl = "http://127.0.0.1:8799";

export interface Connection {
  url: string;
  paused: boolean;
  online: boolean;
}
export interface Status {
  url: string;
  connection: Connection | null;
  challenge: { code: string; intervalMs: number } | null;
  notice: string | null;
  toolsRegistered: boolean;
  revokePending: boolean;
}

export type Request =
  | { action: "status" | "check" | "cancel" | "disconnect" | "retry_revoke" }
  | { action: "discover"; url: string }
  | { action: "install"; url: string }
  | { action: "set_paused"; paused: boolean };

export function nativeMausBot<T = Status>(request: Request): Promise<T> {
  return invoke<T>("native_mausbot", { request });
}

export { isTauri as available };
