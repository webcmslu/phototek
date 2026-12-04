// The folder layouts of an import, as the importer applies them
// (src-tauri/src/importer.rs: layout_path, slot_key): shown in the import
// window before anything is copied, so they must give the same folders.

/** The layout of a library that never chose one: 2026/2026-11 Marbella. */
export const DEFAULT_LAYOUT = "{YYYY}/{YYYY}-{MM} {label}";

/** The layouts offered by name; any other pattern is a custom one. */
export const LAYOUT_PRESETS = [
  DEFAULT_LAYOUT,
  "{YYYY}/{YYYY}-{MM}-{DD} {label}",
  "{YYYY}/{MM}/{DD}/{label}",
  "{YYYY}-{MM} {label}",
];

/** A taken date (wall-clock ms) as year, month and day. */
function parts(taken: number | null): [string, string, string] {
  const date = new Date(taken ?? 0);
  return [
    String(date.getUTCFullYear()).padStart(4, "0"),
    String(date.getUTCMonth() + 1).padStart(2, "0"),
    String(date.getUTCDate()).padStart(2, "0"),
  ];
}

/** What the labels are given by: the day, the month or the year, as finely as the layout sorts. */
export function slotKey(layout: string, taken: number | null): string {
  const [year, month, day] = parts(taken);
  if (layout.includes("{DD}")) return `${year}-${month}-${day}`;
  if (layout.includes("{MM}")) return `${year}-${month}`;
  return year;
}

/** Same rules as the importer's clean_folder_name. */
function cleanName(name: string): string | null {
  // eslint-disable-next-line no-control-regex
  const cleaned = name.replace(/[/\\:*?"<>|\u0000-\u001f\u007f]/g, "-").trim().replace(/^\.+/, "").trim();
  return cleaned && cleaned.length <= 100 ? cleaned : null;
}

/** Where a photo goes in the library: "2026/2026-11 Marbella". */
export function layoutPath(layout: string, taken: number | null, label: string): string {
  const [year, month, day] = parts(taken);
  const text = layout
    .replaceAll("{YYYY}", year)
    .replaceAll("{MM}", month)
    .replaceAll("{DD}", day)
    .replaceAll("{label}", label.trim().replace(/[/\\]/g, "-"));
  const folders = text
    .split(/[/\\]/)
    .map((part) => cleanName(part.split(/\s+/).filter(Boolean).join(" ").replace(/^[-_\s]+|[-_\s]+$/g, "")))
    .filter((part): part is string => part !== null);
  return folders.length > 0 ? folders.join("/") : year;
}
