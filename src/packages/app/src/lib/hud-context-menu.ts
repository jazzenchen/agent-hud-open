export interface ContextMenuTarget {
  closest?: (selector: string) => unknown;
  isContentEditable?: boolean;
}

const EDITABLE =
  'input, textarea, select, [contenteditable="true"], [contenteditable=""]';

/**
 * Whether a right-click on the HUD should open Agent HUD's native context menu
 * instead of the webview's default editing/copy menu.
 */
export function shouldOpenHUDContextMenu(
  target: ContextMenuTarget | null | undefined,
  selectedText = "",
): boolean {
  if (selectedText.trim().length > 0) return false;
  if (target?.isContentEditable) return false;
  if (typeof target?.closest === "function" && target.closest(EDITABLE)) {
    return false;
  }
  return true;
}
