<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount } from "svelte";
  import {
    listRecentLibraries,
    openLibrary,
    pickLibraryFolder,
    removeRecentLibrary,
    type LibraryInfo,
    type RecentLibrary,
  } from "./lib/api";
  import LibraryView from "./lib/LibraryView.svelte";
  import DemoBanner from "./lib/DemoBanner.svelte";
  import ServerSetup from "./lib/ServerSetup.svelte";
  import FolderPicker from "./lib/FolderPicker.svelte";
  import PlusSheet from "./lib/PlusSheet.svelte";
  import { plus, refreshPlus } from "./lib/plus.svelte";
  import AboutButton from "./lib/AboutButton.svelte";
  import { autoBackup, scheduleBackground, startBackup } from "./lib/phone";
  import { invoke } from "@tauri-apps/api/core";
  import SettingsButton from "./lib/SettingsButton.svelte";
  import { suppressDefaultMenu } from "./lib/contextMenu";
  import { errorText, locale, t } from "./lib/i18n";
  import {
    folderToken,
    folderUrl,
    forgetServer,
    inBrowser,
    listFolders,
    rememberFolderToken,
    server,
    serverBase,
    type ServerFolder,
    inPhoneApp,
    DEMO_SERVER,
    onDemoPage,
    logIn,
    savedServers,
    saveServer,
    serverUrl,
    useServer,
    type Server,
  } from "./lib/platform";

  let library = $state<LibraryInfo | null>(null);
  /** In a browser: the server's settings page (setup.rs), first or asked for with `?setup`. */
  let setup = $state<{ changing: boolean } | null>(null);
  let recents = $state<RecentLibrary[]>([]);
  let error = $state<string | null>(null);
  let busy = $state(false);

  /** The Phototek servers connected to before (NAS), and the form to add one. */
  let servers = $state<Server[]>(savedServers());
  let connecting = $state<{ address: string; password: string } | null>(null);

  /** A server's photo folders, to choose one: after connecting, or from "‹ Folders". */
  let choosing = $state<{
    base: string;
    folders: ServerFolder[];
    /** Typed when connecting. */
    password: string;
    current: string | null;
    /** A folder whose password is asked straight away. */
    ask?: ServerFolder;
  } | null>(null);
  /** The folders of the server whose library is open: more than one shows "‹ Folders" (in a browser). */
  let serverFolders = $state<ServerFolder[]>([]);
  /** The folders of each saved server with several, by its own address: listed under it on the welcome screen. */
  let savedFolders = $state<Record<string, ServerFolder[]>>({});

  /** Lists, under each saved server, its folders: one click opens one. */
  function refreshSavedFolders() {
    for (const entry of servers) {
      const base = serverBase(entry.url);
      void foldersOf(base).then((folders) => {
        if (folders.length > 1) savedFolders[base] = folders;
        else delete savedFolders[base];
      });
    }
  }

  /** "192.168.1.80:8642", for a server listed with its folders. */
  const hostOf = (base: string) => {
    try {
      return new URL(base).host;
    } catch {
      return base;
    }
  };

  /** Opens a folder of a saved server: with its remembered login, else after its password. */
  async function openSavedFolder(entry: Server, folder: ServerFolder) {
    const base = serverBase(entry.url);
    const url = folderUrl(base, folder.id);
    const token = folder.locked ? (folderToken(url) ?? (entry.url === url ? entry.token : null)) : null;
    const folders = savedFolders[base] ?? [folder];
    if (folder.locked && !token) {
      choosing = { base, folders, password: "", current: null, ask: folder };
      return;
    }
    await openFolder({ url, token, name: folder.name }, folder);
    // A login the server forgot: openFolder asks for the password.
  }

  /** The folders of a server, or none when it can't say (older server). */
  async function foldersOf(base: string): Promise<ServerFolder[]> {
    try {
      return (await listFolders(base))?.folders ?? [];
    } catch {
      return [];
    }
  }

  /** Opens a server's library; with a password, logs in first. A server with several folders shows them first. */
  async function connect(address: string, password: string | null, known?: Server) {
    busy = true;
    error = null;
    const url = known?.url ?? serverUrl(address);
    try {
      if (!known) {
        const folders = await foldersOf(url);
        if (folders.length > 1) {
          choosing = { base: url, folders, password: password ?? "", current: null };
          connecting = null;
          return;
        }
      }
      const token = password === null ? (known?.token ?? null) : await logIn(url, password);
      await openServer({ url, token });
    } catch (e) {
      failedToConnect(e, url, known);
    } finally {
      busy = false;
    }
  }

  /** Opens the library of a server (or of one of its folders), logged in to. */
  async function openServer(chosen: Server) {
    const { url, token } = chosen;
    useServer({ url, token });
    try {
      const opened = await openLibrary("");
      saveServer({ url, token, name: opened.name });
      if (inPhoneApp && autoBackup() && plus.owned) {
        startBackup().catch(() => {});
        // With the server's current address and token.
        scheduleBackground(true).catch(() => {});
      }
      servers = savedServers();
      connecting = null;
      choosing = null;
      library = opened;
      void foldersOf(serverBase(url)).then((folders) => (serverFolders = folders));
    } catch (e) {
      useServer(null);
      throw e;
    }
  }

  function failedToConnect(e: unknown, url: string, known?: Server) {
    {
      const message = e instanceof Error ? e.message : errorText(e);
      error =
        message === "wrong password"
          ? t("Wrong password.")
          : known && /401|Unauthorized/i.test(message)
            ? t("The server asks for its password again.")
            : t("Can't reach the Phototek server at {address}: {message}", { address: url, message });
      // A saved server whose password changed: ask for it.
      if (known && /401|Unauthorized/i.test(message)) connecting = { address: url, password: "" };
    }
  }

  /** A folder chosen in the list: opened (in a browser, at its own address). */
  async function openFolder(chosen: Server, folder: ServerFolder) {
    rememberFolderToken(chosen.url, chosen.token);
    if (inBrowser) {
      location.assign(`${chosen.url}/`);
      return;
    }
    busy = true;
    error = null;
    try {
      await openServer(chosen);
    } catch (e) {
      const message = e instanceof Error ? e.message : errorText(e);
      if (/401|Unauthorized/i.test(message)) {
        // A remembered login the server forgot (password changed): ask.
        rememberFolderToken(chosen.url, null);
        const base = serverBase(chosen.url);
        const folders = choosing?.folders ?? savedFolders[base] ?? [folder];
        choosing = { base, folders, password: "", current: null, ask: folder };
      } else {
        failedToConnect(e, chosen.url);
      }
    } finally {
      busy = false;
    }
  }

  /** "‹ Folders": back to the list of the server's folders. */
  async function showFolders() {
    const current = server();
    if (!current) return;
    const base = serverBase(current.url);
    const id = /\/l\/([^/]+)$/.exec(current.url)?.[1];
    if (inBrowser) {
      location.assign("/");
      return;
    }
    library = null;
    useServer(null);
    const folders = serverFolders.length ? serverFolders : await foldersOf(base);
    choosing = { base, folders, password: "", current: id ? decodeURIComponent(id) : (folders[0]?.id ?? null) };
  }

  /** True while a folder is dragged over the welcome screen. */
  let dropping = $state(false);

  onMount(() => {
    // In a browser, the server has one library: open it straight away.
    if (inBrowser) {
      void startInBrowser();
      return;
    }
    // The phone app shows a server's library: the last one used, or the
    // form to add one.
    if (inPhoneApp) {
      void refreshPlus();
      refreshSavedFolders();
      // On a TV (Android TV), the interface made for the remote.
      // (VITE_PHOTOTEK_TV=1 makes a test build act as a TV, on a phone.)
      invoke<boolean>("is_television")
        .then((tv) => (tv || import.meta.env.VITE_PHOTOTEK_TV === "1") && location.replace("tv/index.html"))
        .catch(() => {});
      const [last] = servers;
      // Development and store screenshots: a server given at build time
      // (never set for a store build).
      const preset = import.meta.env.VITE_PHOTOTEK_SERVER as string | undefined;
      if (last) void connect(last.url, null, last);
      else if (preset) void connect(preset, "");
      else connecting = { address: "", password: "" };
      return;
    }
    refreshRecents();
    refreshSavedFolders();
    // A folder dropped on the window opens as a library, on the welcome
    // screen only: in a library the window has other things to do.
    const unlisten = getCurrentWebview().onDragDropEvent((event) => {
      const kind = event.payload.type;
      if (library || busy) {
        dropping = false;
        return;
      }
      if (kind === "enter" || kind === "over") dropping = true;
      else if (kind === "leave") dropping = false;
      else if (kind === "drop") {
        dropping = false;
        const [path] = event.payload.paths;
        if (event.payload.paths.length > 1) {
          error = t("Drop one folder at a time.");
        } else if (path) {
          open(path);
        }
      }
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  });

  /**
   * In a browser: a server installed by a NAS package first asks for its
   * photo folder. Then, with several folders, its home page lists them;
   * each one is at its own address (`/l/<id>/`), and asks for its password.
   */
  async function startInBrowser() {
    let listing: Awaited<ReturnType<typeof listFolders>> = null;
    try {
      listing = await listFolders("");
    } catch {
      // Not answering: the error shows below.
    }
    if (listing?.needed) {
      setup = { changing: false };
      return;
    }
    if (new URLSearchParams(location.search).has("setup")) {
      setup = { changing: true };
      return;
    }
    const folders = listing?.folders ?? [];
    serverFolders = folders;
    const here = server()?.url ?? "";
    if (here === "" && folders.length > 1) {
      choosing = { base: "", folders, password: "", current: null };
      return;
    }
    busy = true;
    try {
      library = await openLibrary("");
    } catch (e) {
      const message = e instanceof Error ? e.message : errorText(e);
      if (/401|Unauthorized/i.test(message) && folders.length > 0) {
        // Its password, then back here with the token.
        rememberFolderToken(here, null);
        const id = decodeURIComponent(/^\/l\/([^/]+)/.exec(here)?.[1] ?? folders[0].id);
        const ask = folders.find((folder) => folder.id === id) ?? folders[0];
        choosing = { base: "", folders, password: "", current: null, ask };
      } else {
        error = message;
      }
    } finally {
      busy = false;
    }
  }

  async function refreshRecents() {
    try {
      recents = await listRecentLibraries();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function open(path: string) {
    busy = true;
    error = null;
    try {
      library = await openLibrary(path);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
    await refreshRecents();
  }

  async function pickAndOpen() {
    error = null;
    try {
      const path = await pickLibraryFolder();
      if (path) await open(path);
    } catch (e) {
      error = errorText(e);
    }
  }

  async function forget(path: string) {
    try {
      recents = await removeRecentLibrary(path);
    } catch (e) {
      error = errorText(e);
    }
  }

  function closeLibrary() {
    if (inBrowser) {
      void showFolders();
      return;
    }
    library = null;
    // Back to the list: this computer's libraries, and the servers with their folders.
    useServer(null);
    servers = savedServers();
    refreshSavedFolders();
    if (!inPhoneApp) refreshRecents();
  }

  const dateFormat = new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  });
</script>

<svelte:window oncontextmenu={suppressDefaultMenu} />

{#if plus.sheet}<PlusSheet />{/if}

{#if setup}
  <ServerSetup changing={setup.changing} />
{:else if library}
  {#key library.path}
    <LibraryView
      {library}
      onclose={closeLibrary}
      backLabel={inBrowser ? (serverFolders.length > 1 ? t("Folders") : null) : t("Libraries")}
    />
  {/key}
  {#if onDemoPage}<DemoBanner />{/if}
{:else}
  <div class="corner"><SettingsButton /><AboutButton /></div>
  <div class="welcome">
    <h1>Phototek</h1>
    <p class="dim">
      {inPhoneApp || inBrowser
        ? t("Your photos, from the Phototek server on your NAS.")
        : t("Browse any folder of photos: a NAS, an external drive or a local disk.")}
    </p>

    {#if !inPhoneApp && !inBrowser}<div class="drop" class:dropping>
      <button class="primary" onclick={pickAndOpen} disabled={busy}>
        {busy ? t("Opening…") : t("Open library folder…")}
      </button>
      <p class="hint">{dropping ? t("Drop to open this folder") : t("or drop a folder here")}</p>
    </div>{/if}

    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    <!-- A library served by a Phototek server, e.g. on the NAS. -->
    {#if choosing}
      <div class="choosing">
        <FolderPicker
          base={choosing.base}
          folders={choosing.folders}
          password={choosing.password}
          current={choosing.current}
          ask={choosing.ask ?? null}
          onopen={(chosen, folder) => openFolder(chosen, folder)}
          oncancel={inBrowser ? undefined : () => ((choosing = null), (servers = savedServers()))}
        />
      </div>
    {:else if connecting}
      <form
        class="connect"
        onsubmit={(event) => {
          event.preventDefault();
          if (connecting) connect(connecting.address, connecting.password);
        }}
      >
        <label>
          <span>{t("Server address")}</span>
          <!-- svelte-ignore a11y_autofocus -->
          <input
            bind:value={connecting.address}
            placeholder="nas.local:8642"
            autocomplete="url"
            autocapitalize="off"
            spellcheck="false"
            autofocus
            required
          />
        </label>
        <label>
          <span>{t("Password, if it has one")}</span>
          <input type="password" bind:value={connecting.password} autocomplete="current-password" />
        </label>
        <div class="connect-buttons">
          {#if !inPhoneApp || servers.length > 0}
            <button type="button" class="link" onclick={() => (connecting = null)}>{t("Cancel")}</button>
          {/if}
          <button type="submit" class="primary" disabled={busy}>{busy ? t("Connecting…") : t("Connect")}</button>
        </div>
      </form>
    {:else if !inBrowser}
      <button class="link connect-link" onclick={() => (connecting = { address: "", password: "" })}>
        {t("Connect to a Phototek server…")}
      </button>
    {/if}

    <!-- Sample photos on our own server: to try the app without a NAS (and
         for App Review). -->
    {#if !inBrowser && !choosing && !servers.some((entry) => entry.url === DEMO_SERVER)}
      <p class="demo">
        {t("No Phototek server yet?")}
        <button class="link" onclick={() => connect(DEMO_SERVER, "")} disabled={busy}>{t("Try the demo")}</button>
      </p>
    {/if}

    {#if servers.length > 0 && !choosing && !inBrowser}
      <section>
        <h2>{t("Phototek servers")}</h2>
        <ul>
          {#each servers as entry (entry.url)}
            {@const base = serverBase(entry.url)}
            {@const folders = savedFolders[base]}
            <li class:with-folders={folders}>
              {#if folders}
                <!-- A server with several folders: each one opens straight away. -->
                <div class="server">
                  <span class="name">{hostOf(base)}</span>
                  <ul class="server-folders">
                    {#each folders as folder (folder.id)}
                      <li>
                        <button
                          class="recent folder"
                          class:last={folderUrl(base, folder.id) === entry.url}
                          onclick={() => openSavedFolder(entry, folder)}
                          disabled={busy}
                        >
                          <span>{folder.name}</span>
                          {#if folder.locked}
                            <svg viewBox="0 0 16 16" width="14" height="14" aria-label={t("Password")}>
                              <rect x="3.5" y="7" width="9" height="7" rx="1.5" />
                              <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
                            </svg>
                          {/if}
                        </button>
                      </li>
                    {/each}
                  </ul>
                </div>
              {:else}
                <button class="recent" onclick={() => connect(entry.url, null, entry)} disabled={busy} title={entry.url}>
                  <span class="name">{entry.name ?? entry.url}</span>
                  <span class="path">{entry.url}</span>
                </button>
              {/if}
              <button
                class="forget"
                onclick={() => {
                  forgetServer(entry.url);
                  servers = savedServers();
                  delete savedFolders[base];
                }}
                aria-label={t("Remove {name} from recent libraries", { name: entry.name ?? entry.url })}
                title={t("Remove from list")}
              >
                ×
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    {#if recents.length > 0 && !choosing}
      <section>
        <h2>{t("Recent libraries")}</h2>
        <ul>
          {#each recents as recent (recent.path)}
            <li class:offline={!recent.available}>
              <button
                class="recent"
                onclick={() => open(recent.path)}
                disabled={busy}
                title={recent.path}
              >
                <span class="name">{recent.name}</span>
                <span class="path">{recent.path}</span>
                <span class="meta">
                  {#if recent.available}
                    {t("Opened {date}", { date: dateFormat.format(recent.lastOpened) })}
                  {:else}
                    {t("Not reachable right now")}
                  {/if}
                </span>
              </button>
              <button
                class="forget"
                onclick={() => forget(recent.path)}
                aria-label={t("Remove {name} from recent libraries", { name: recent.name })}
                title={t("Remove from list")}
              >
                ×
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
{/if}

<style>
  .corner {
    position: fixed;
    top: max(12px, env(safe-area-inset-top));
    right: max(12px, env(safe-area-inset-right));
    display: flex;
    gap: 6px;
  }

  .choosing {
    margin-top: 28px;
  }

  .welcome {
    max-width: 560px;
    margin: 0 auto;
    padding: calc(64px + env(safe-area-inset-top)) 24px 32px;
    text-align: center;
  }

  h1 {
    margin: 0 0 4px;
    font-size: 28px;
    font-weight: 650;
  }

  h2 {
    margin: 40px 0 8px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-dim);
    text-align: left;
  }

  .dim {
    color: var(--text-dim);
  }

  .drop {
    margin-top: 24px;
    padding: 24px 16px 18px;
    border: 2px dashed var(--border);
    border-radius: 14px;
    transition:
      border-color 0.15s,
      background 0.15s;
  }

  .drop.dropping {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }

  .hint {
    margin: 10px 0 0;
    font-size: 12px;
    color: var(--text-dim);
  }

  .dropping .hint {
    color: var(--accent);
    font-weight: 600;
  }

  .primary {
    padding: 10px 20px;
    border: none;
    border-radius: 8px;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
    cursor: pointer;
  }

  .primary:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .error {
    margin: 16px 0 0;
    color: var(--danger);
    user-select: text;
    -webkit-user-select: text;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    overflow: hidden;
  }

  li {
    display: flex;
    align-items: stretch;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  .recent {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    padding: 10px 14px;
    border: none;
    background: none;
    text-align: left;
    cursor: pointer;
  }

  .recent:hover:not(:disabled),
  .forget:hover {
    background: var(--surface-hover);
  }

  .name {
    font-weight: 600;
  }

  .path,
  .meta {
    font-size: 12px;
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .offline .name {
    color: var(--text-dim);
  }

  .offline .meta {
    color: var(--warn);
  }

  .link {
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
  }

  .connect-link {
    margin-top: 14px;
    font-size: 13px;
  }

  .demo {
    margin: 10px 0 0;
    font-size: 13px;
    color: var(--text-dim);
  }

  .demo .link {
    font-size: 13px;
  }

  .connect {
    display: grid;
    gap: 10px;
    margin-top: 18px;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    text-align: left;
  }

  .connect label {
    display: grid;
    gap: 4px;
    font-size: 12px;
    color: var(--text-dim);
  }

  .connect input {
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: 14px;
  }

  .connect-buttons {
    display: flex;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 4px;
  }

  .server {
    flex: 1;
    min-width: 0;
    padding: 10px 0 6px 14px;
    text-align: left;
  }

  .server-folders {
    margin: 6px 0 0;
    border: none;
    border-radius: 0;
    background: none;
  }

  .server-folders li + li {
    border-top: none;
  }

  .recent.folder {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 10px;
    border-radius: 7px;
  }

  .recent.folder.last {
    font-weight: 600;
  }

  .recent.folder svg {
    flex: none;
    fill: none;
    stroke: var(--text-dim);
    stroke-width: 1.4;
  }

  li.with-folders .forget {
    align-self: flex-start;
    height: 40px;
  }

  .forget {
    width: 40px;
    border: none;
    background: none;
    font-size: 18px;
    color: var(--text-dim);
    cursor: pointer;
  }
</style>
