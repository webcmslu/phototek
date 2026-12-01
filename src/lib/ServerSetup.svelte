<!--
  The Phototek server's settings, chosen in the browser: on the first visit
  after a NAS package installed it (nothing asked at install), and later at
  `/?setup` (Settings → Server settings…) to change them. See src-tauri/server/src/setup.rs.

  The server can show several photo folders, each with its own password (or
  none). Changing the settings asks for the admin password, if there is one.

  Saving restarts the server; this page waits for it, then opens the home page.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "./i18n";

  interface Props {
    /** False on the first visit; true when changing the settings later. */
    changing: boolean;
  }
  let { changing }: Props = $props();

  interface Child {
    name: string;
    path: string;
  }
  interface Info {
    needed: boolean;
    root: string;
    path: string;
    parent: string | null;
    children: Child[];
    libraries: { id: string; name: string; path: string; hasPassword: boolean }[];
    hasPassword: boolean;
    faces: boolean;
    content: boolean;
  }
  /** A photo folder as edited here. */
  interface Row {
    /** `null` for a folder added now. */
    id: string | null;
    name: string;
    path: string;
    hasPassword: boolean;
    /** Keep the password it has. */
    keep: boolean;
    /** The new one; empty for none. */
    password: string;
  }

  const ADMIN_KEY = "phototek.admin";
  let adminToken = $state<string | null>(sessionStorage.getItem(ADMIN_KEY));
  /** The admin password is asked first. */
  let locked = $state(false);
  let adminTyped = $state("");

  let info = $state<Info | null>(null);
  let rows = $state<Row[]>([]);
  /** On the first visit: the folder chosen in the browser. */
  let chosen = $state<string | null>(null);
  /** The folder browser is open to add a folder. */
  let adding = $state(false);
  let password = $state("");
  let keepPassword = $state(true);
  let faces = $state(true);
  let content = $state(true);
  let error = $state<string | null>(null);
  let restarting = $state(false);

  const headers = (): Record<string, string> => ({
    "Content-Type": "application/json",
    ...(adminToken ? { Authorization: `Bearer ${adminToken}` } : {}),
  });

  async function browse(path?: string): Promise<boolean> {
    error = null;
    try {
      const query = path ? `?path=${encodeURIComponent(path)}` : "";
      const response = await fetch(`/api/setup${query}`, { headers: headers() });
      if (response.status === 401) {
        locked = true;
        return false;
      }
      if (!response.ok) throw new Error(response.statusText);
      info = await response.json();
      return true;
    } catch {
      error = t("The server doesn't answer. Try again in a moment.");
      return false;
    }
  }

  async function load() {
    if (!(await browse()) || !info) return;
    locked = false;
    faces = info.faces;
    content = info.content;
    keepPassword = info.hasPassword;
    rows = info.libraries.map((library) => ({
      id: library.id,
      name: library.name,
      path: library.path,
      hasPassword: library.hasPassword,
      keep: library.hasPassword,
      password: "",
    }));
    // On the first visit, open where the photos probably are.
    const first = info.libraries[0]?.path;
    if (first) await browse(first.slice(0, first.lastIndexOf("/")) || undefined);
  }

  onMount(load);

  async function logInAsAdmin() {
    error = null;
    try {
      const response = await fetch("/api/setup/login", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ password: adminTyped }),
      });
      if (response.status === 401) {
        error = t("Wrong password.");
        return;
      }
      if (!response.ok) throw new Error(response.statusText);
      adminToken = ((await response.json()) as { token: string }).token;
      sessionStorage.setItem(ADMIN_KEY, adminToken);
      adminTyped = "";
      await load();
    } catch {
      error = t("The server doesn't answer. Try again in a moment.");
    }
  }

  /** "volume1/Photos/Family" rather than "/nas/volume1/Photos/Family". */
  const shown = (path: string) => (info ? path.slice(info.root.length).replace(/^\/+/, "") || "/" : path);

  function pick(child: Child) {
    if (!changing) {
      chosen = child.path;
      return;
    }
    if (!rows.some((row) => row.path === child.path)) {
      rows.push({ id: null, name: child.name, path: child.path, hasPassword: false, keep: false, password: "" });
    }
    adding = false;
  }

  const ready = $derived(changing ? rows.length > 0 && rows.every((row) => row.name.trim()) : chosen !== null);

  async function save() {
    if (!ready) return;
    error = null;
    const libraries = changing
      ? rows.map((row) => ({
          id: row.id,
          name: row.name.trim(),
          path: row.path,
          password: row.hasPassword && row.keep ? null : row.password,
        }))
      : // The first folder's password is also the admin password.
        [{ id: null, name: "", path: chosen, password }];
    try {
      const response = await fetch("/api/setup", {
        method: "POST",
        headers: headers(),
        body: JSON.stringify({
          libraries,
          password: changing && keepPassword ? null : password,
          faces,
          content,
        }),
      });
      if (!response.ok) throw new Error(await response.text());
    } catch (e) {
      error = e instanceof Error && e.message ? e.message : t("The settings can't be saved.");
      return;
    }
    restarting = true;
    // The server ends, Docker starts it again: wait for it.
    await new Promise((resolve) => setTimeout(resolve, 2000));
    for (let tries = 0; tries < 120; tries++) {
      try {
        const response = await fetch("/api/folders");
        if (response.ok && !(await response.json()).needed) break;
      } catch {
        // Not back yet.
      }
      await new Promise((resolve) => setTimeout(resolve, 1000));
    }
    // A new admin password: log in again next time.
    sessionStorage.removeItem(ADMIN_KEY);
    location.replace("/");
  }
</script>

<div class="setup">
  <h1>{changing ? t("Server settings") : t("Welcome to Phototek")}</h1>
  {#if restarting}
    <p class="dim">{t("Phototek starts with these settings…")}</p>
    <progress></progress>
  {:else if locked}
    <form
      class="admin"
      onsubmit={(event) => {
        event.preventDefault();
        void logInAsAdmin();
      }}
    >
      <p class="dim">{t("The server settings have their own password.")}</p>
      <!-- svelte-ignore a11y_autofocus -->
      <input type="password" bind:value={adminTyped} placeholder={t("Admin password")} autofocus required />
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <footer>
        <button type="button" class="secondary" onclick={() => location.replace("/")}>{t("Cancel")}</button>
        <button type="submit" class="primary">{t("Open")}</button>
      </footer>
    </form>
  {:else}
    {#if !changing}
      <p class="dim">{t("Phototek runs on your NAS. Choose the folder that holds your photos.")}</p>
    {/if}

    <section>
      <h2>{changing ? t("Photo folders") : t("Photo folder")}</h2>
      {#if changing}
        <ul class="rows">
          {#each rows as row, i (row.path)}
            <li class="row">
              <div class="row-head">
                <input class="name" bind:value={row.name} aria-label={t("Name")} placeholder={t("Name")} />
                <button class="link danger" onclick={() => rows.splice(i, 1)} disabled={rows.length === 1}>
                  {t("Remove")}
                </button>
              </div>
              <p class="note">{shown(row.path)}{i === 0 ? ` · ${t("Also at the server's own address")}` : ""}</p>
              {#if row.hasPassword}
                <label class="check"><input type="checkbox" bind:checked={row.keep} /> {t("Keep its password")}</label>
              {/if}
              {#if !(row.hasPassword && row.keep)}
                <input type="password" bind:value={row.password} placeholder={t("Password (none if empty)")} />
              {/if}
            </li>
          {/each}
        </ul>
        {#if !adding}
          <button class="link add" onclick={() => (adding = true)}>+ {t("Add a folder…")}</button>
        {/if}
      {/if}
      {#if info && (!changing || adding)}
        <div class="browser">
          <div class="where">
            {#if info.parent}
              <button class="link" onclick={() => info?.parent && browse(info.parent)}>‹ {t("Back")}</button>
            {/if}
            <span>{shown(info.path)}</span>
          </div>
          <ul>
            {#each info.children as child (child.path)}
              <li class:chosen={chosen === child.path}>
                <button class="pick" onclick={() => pick(child)}>
                  {#if !changing}<span class="radio" aria-hidden="true"></span>{:else}<span aria-hidden="true">+</span>{/if}
                  {child.name}
                </button>
                <button class="open" onclick={() => browse(child.path)} aria-label={t("Open {name}", { name: child.name })}
                  >›</button
                >
              </li>
            {:else}
              <li class="empty">{t("No folders here.")}</li>
            {/each}
          </ul>
        </div>
        {#if changing}
          <button class="link add" onclick={() => (adding = false)}>{t("Cancel")}</button>
        {:else}
          <p class="chosen-path">
            {chosen ? t("Photos from: {folder}", { folder: shown(chosen) }) : t("No folder chosen yet.")}
          </p>
        {/if}
      {/if}
    </section>

    <section>
      <h2>{changing ? t("Admin password") : t("Password")}</h2>
      {#if changing && info?.hasPassword}
        <label class="check"><input type="checkbox" bind:checked={keepPassword} /> {t("Keep the current password")}</label>
      {/if}
      {#if !(changing && keepPassword && info?.hasPassword)}
        <input type="password" bind:value={password} placeholder={t("None: anyone at home can see the photos")} />
        <p class="note">
          {changing
            ? t("Asked to change these settings. Each folder above has its own password.")
            : t("Asked by browsers and the apps. Recommended if guests use your Wi-Fi.")}
        </p>
      {/if}
    </section>

    <section>
      <h2>{t("Finding")}</h2>
      <label class="check"><input type="checkbox" bind:checked={faces} /> {t("People: find and group the faces")}</label>
      <label class="check">
        <input type="checkbox" bind:checked={content} />
        {t("Search by content: “beach”, “dog”, “birthday”…")}
      </label>
      <p class="note">{t("The first pass takes a while on a NAS: hours, or a day or two for a very large library.")}</p>
    </section>

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <footer>
      {#if changing}<button class="secondary" onclick={() => location.replace("/")}>{t("Cancel")}</button>{/if}
      <button class="primary" disabled={!ready} onclick={save}>
        {changing ? t("Save and Restart") : t("Start Phototek")}
      </button>
    </footer>
  {/if}
</div>

<style>
  .setup {
    max-width: 560px;
    margin: 0 auto;
    padding: 48px 16px;
    color: var(--text);
  }

  h1 {
    margin: 0 0 8px;
    font-size: 28px;
  }

  h2 {
    margin: 0 0 8px;
    font-size: 14px;
    font-weight: 650;
  }

  .dim,
  .note {
    color: var(--text-dim);
  }

  .note {
    margin: 6px 0 0;
    font-size: 12px;
  }

  section {
    margin-top: 24px;
  }

  .browser {
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    overflow: hidden;
  }

  .where {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    font-size: 13px;
    color: var(--text-dim);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 300px;
    overflow-y: auto;
  }

  li {
    display: flex;
    border-bottom: 1px solid var(--border);
  }

  li:last-child {
    border-bottom: none;
  }

  li.empty {
    padding: 12px;
    color: var(--text-dim);
    font-size: 13px;
  }

  li button {
    border: none;
    background: none;
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }

  .pick {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    text-align: left;
  }

  .open {
    width: 44px;
    font-size: 20px;
    color: var(--text-dim);
  }

  li button:hover {
    background: var(--surface-hover);
  }

  .radio {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 1.5px solid var(--border);
    flex: none;
  }

  li.chosen .radio {
    border: 4px solid var(--accent);
  }

  .chosen-path {
    margin: 8px 0 0;
    font-size: 13px;
  }

  .link {
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    padding: 0;
    cursor: pointer;
  }

  .rows {
    max-height: none;
    overflow: visible;
    display: grid;
    gap: 10px;
    margin-bottom: 10px;
  }

  .rows li.row {
    display: block;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
  }

  .row-head {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .row .note {
    margin: 4px 0 8px;
  }

  .danger {
    color: var(--danger);
    font-size: 13px;
  }

  .danger:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .add {
    margin: 8px 0;
  }

  .admin {
    display: grid;
    gap: 12px;
    margin-top: 24px;
  }

  input.name,
  input[type="password"] {
    width: 100%;
    box-sizing: border-box;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 0;
    font-size: 14px;
  }

  .error {
    color: var(--danger);
  }

  progress {
    width: 100%;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 28px;
  }

  footer button {
    padding: 9px 18px;
    border-radius: 8px;
    font: inherit;
    cursor: pointer;
  }

  footer button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .primary {
    border: none;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
  }

  .secondary {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
  }
</style>
