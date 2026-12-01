// Where the interface runs: in the desktop app (Tauri), or in a browser
// served by the Phototek server on a NAS. In a browser there is no Tauri:
// commands go over HTTP (see `invoke` in api.ts), and the few window
// features used here fall back to what browsers offer.
import { getCurrentWindow } from "@tauri-apps/api/window";

/** True in a browser, served by the Phototek server. */
export const inBrowser =
  typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);

/**
 * True in the phone app (iOS, Android): Tauri, but with no library of its
 * own: it always shows a Phototek server's (see src-tauri/src/mobile.rs).
 * iPads say they are Macs, but Macs have no touch screen.
 */
export const inPhoneApp =
  typeof navigator !== "undefined" &&
  !inBrowser &&
  (/Android|iPhone|iPad|iPod/i.test(navigator.userAgent) ||
    (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1));

/** The public demo: a Phototek server with sample photos (web/k8s/demo). */
export const DEMO_SERVER = "https://demo-phototek.webcms.lu";

/** True on the demo's own page, in a visitor's browser. */
export const onDemoPage =
  inBrowser &&
  typeof location !== "undefined" &&
  location.origin === DEMO_SERVER;

/** True where the desktop's native menus, window and updates aren't there. */
export const noDesktop = inBrowser || inPhoneApp;

/** A Phototek server the interface talks to instead of the app's own commands. */
export interface Server {
  /** "" for the server that served the page; else e.g. "http://nas.local:8642". */
  url: string;
  /** From `POST /api/login`, when the server has a password. */
  token: string | null;
  /** Its library's name, once known. */
  name?: string;
}

// --- Folders: a server can show several photo folders, each at `/l/<id>` ---

/** A photo folder of a server, as its home page lists it. */
export interface ServerFolder {
  id: string;
  name: string;
  /** A password is asked. */
  locked: boolean;
}

/** The server's own address, from one of its folders' ("http://nas:8642/l/parents" → "http://nas:8642"). */
export function serverBase(url: string): string {
  return url.replace(/\/l\/[^/]+$/, "");
}

/** The address of one of a server's folders. */
export function folderUrl(base: string, id: string): string {
  return `${base}/l/${encodeURIComponent(id)}`;
}

/**
 * The folders of the server at `base` (`""` for the page's own): `null` for
 * a server from before there were several. `needed` while it isn't set up.
 */
export async function listFolders(
  base: string,
): Promise<{ needed: boolean; folders: ServerFolder[] } | null> {
  const response = await fetch(`${base}/api/folders`);
  if (response.status === 404) return null;
  if (!response.ok)
    throw new Error(`${response.status} ${response.statusText}`);
  return await response.json();
}

// The tokens of the folders logged in to, by address: switching back to a
// folder doesn't ask for its password again.
const FOLDER_TOKENS_KEY = "phototek.folder.tokens";

function folderTokens(): Record<string, string> {
  try {
    const tokens = JSON.parse(localStorage.getItem(FOLDER_TOKENS_KEY) ?? "{}");
    return tokens && typeof tokens === "object" ? tokens : {};
  } catch {
    return {};
  }
}

/** The token of a folder logged in to before, if any. */
export function folderToken(url: string): string | null {
  return folderTokens()[url] ?? null;
}

/** Remembers the token of a folder (`null` forgets it). */
export function rememberFolderToken(url: string, token: string | null) {
  const tokens = folderTokens();
  if (token) tokens[url] = token;
  else delete tokens[url];
  try {
    localStorage.setItem(FOLDER_TOKENS_KEY, JSON.stringify(tokens));
  } catch {
    // Asked again next time.
  }
}

/** In a browser: the folder of the page's address (`/l/<id>/…`), or the server's own. */
function browserServer(): Server {
  const match = /^\/l\/([^/]+)/.exec(
    typeof location === "undefined" ? "" : location.pathname,
  );
  const url = match ? `/l/${match[1]}` : "";
  return { url, token: folderToken(url) };
}

/** The server in use: the page's own in a browser; in the app, one chosen on the welcome screen. */
let current: Server | null = inBrowser ? browserServer() : null;

export const server = (): Server | null => current;

export function useServer(next: Server | null) {
  current = next ?? (inBrowser ? browserServer() : null);
}

const SERVERS_KEY = "phototek.servers";

/** The servers this app connected to, most recent first. */
export function savedServers(): Server[] {
  try {
    const list = JSON.parse(localStorage.getItem(SERVERS_KEY) ?? "[]");
    return Array.isArray(list) ? list : [];
  } catch {
    return [];
  }
}

/** Remembers a server first in the list: one entry per server, with the folder last opened. */
export function saveServer(entry: Server) {
  const base = serverBase(entry.url);
  const list = [
    entry,
    ...savedServers().filter((other) => serverBase(other.url) !== base),
  ].slice(0, 8);
  try {
    localStorage.setItem(SERVERS_KEY, JSON.stringify(list));
  } catch {
    // Not remembered this time.
  }
}

export function forgetServer(url: string) {
  try {
    localStorage.setItem(
      SERVERS_KEY,
      JSON.stringify(savedServers().filter((other) => other.url !== url)),
    );
  } catch {
    // Still listed.
  }
}

/** "nas.local:8642" → "http://nas.local:8642", without a trailing slash. */
export function serverUrl(typed: string): string {
  const trimmed = typed.trim().replace(/\/+$/, "");
  return /^https?:\/\//i.test(trimmed) ? trimmed : `http://${trimmed}`;
}

/** Logs in to a server; resolves with its token (`null` when it has no password). */
export async function logIn(
  url: string,
  password: string,
): Promise<string | null> {
  const response = await fetch(`${url}/api/login`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ password }),
  });
  if (response.status === 401) throw new Error("wrong password");
  if (!response.ok)
    throw new Error(`${response.status} ${response.statusText}`);
  const { token } = (await response.json()) as { token: string };
  return token;
}

/** The window's full screen state, in the app or in a browser. */
export function appWindow(): {
  isFullscreen: () => Promise<boolean>;
  setFullscreen: (on: boolean) => Promise<void>;
} {
  if (!noDesktop) return getCurrentWindow();
  // The phone app always fills the screen. WebKit's own full screen mode
  // there showed a "tauri://localhost is in full screen" banner and left a
  // gap at the top of the page after it ended.
  if (inPhoneApp)
    return { isFullscreen: async () => true, setFullscreen: async () => {} };
  return {
    isFullscreen: async () => document.fullscreenElement !== null,
    setFullscreen: async (on) => {
      if (on && !document.fullscreenElement)
        await document.documentElement.requestFullscreen();
      else if (!on && document.fullscreenElement)
        await document.exitFullscreen();
    },
  };
}
