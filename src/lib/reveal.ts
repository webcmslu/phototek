// Shows a photo's file in the system's file manager, selected, so that the
// user can move, rename or delete it there: the app itself never changes
// the library's files.
import { invoke } from "@tauri-apps/api/core";
import { sep } from "@tauri-apps/api/path";
import { t } from "./i18n";

const platform = navigator.userAgent;

/** "Show in Finder", "Show in Explorer" or "Show in Files". */
export const REVEAL_LABEL = platform.includes("Mac")
  ? t("Show in Finder")
  : platform.includes("Windows")
    ? t("Show in Explorer")
    : t("Show in Files");

/**
 * Shows a file or folder (a full path) selected in the file manager. Through
 * the app (`reveal_in_folder`): on Windows it asks Explorer itself, which
 * also works for network drives where the opener plugin did nothing.
 */
export function revealItemInDir(path: string): Promise<void> {
  return invoke("reveal_in_folder", { path });
}

export function revealPhoto(
  libraryPath: string,
  relPath: string,
): Promise<void> {
  const separator = sep();
  const root = libraryPath.endsWith(separator)
    ? libraryPath
    : libraryPath + separator;
  return revealItemInDir(root + relPath.split("/").join(separator));
}
