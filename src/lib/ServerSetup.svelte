<!--
  The Phototek server's settings, chosen in the browser: on the first visit
  after a NAS package installed it (nothing asked at install), and later at
  `/?setup` (Settings → Server settings…) to change them. See src-tauri/server/src/setup.rs.

  Saving restarts the server; this page waits for it, then opens the library.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "./i18n";

  interface Props {
    /** False on the first visit; true when changing the settings later. */
    changing: boolean;
  }
  let { changing }: Props = $props();

  interface Folder {
    name: string;
    path: string;
  }
  interface Info {
    needed: boolean;
    root: string;
    path: string;
    parent: string | null;
    folders: Folder[];
    library: string | null;
    hasPassword: boolean;
    faces: boolean;
    content: boolean;
  }

  let info = $state<Info | null>(null);
  let library = $state<string | null>(null);
  let password = $state("");
  let keepPassword = $state(true);
  let faces = $state(true);
  let content = $state(true);
  let error = $state<string | null>(null);
  let restarting = $state(false);

  async function browse(path?: string) {
    error = null;
    try {
      const query = path ? `?path=${encodeURIComponent(path)}` : "";
      const response = await fetch(`/api/setup${query}`);
      if (!response.ok) throw new Error(response.statusText);
      info = await response.json();
    } catch {
      error = t("The server doesn't answer. Try again in a moment.");
    }
  }

  onMount(async () => {
    await browse();
    if (!info) return;
    library = info.library;
    faces = info.faces;
    content = info.content;
    keepPassword = info.hasPassword;
    // Open where the current photo folder is.
    if (info.library) await browse(info.library.slice(0, info.library.lastIndexOf("/")) || undefined);
  });

  /** "volume1/Photos/Family" rather than "/nas/volume1/Photos/Family". */
  const shown = (path: string) => (info ? path.slice(info.root.length).replace(/^\/+/, "") || "/" : path);

  async function save() {
    if (!library) return;
    error = null;
    try {
      const response = await fetch("/api/setup", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          library,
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
        const response = await fetch("/api/setup");
        if (response.status === 401 || (response.ok && !(await response.json()).needed)) break;
      } catch {
        // Not back yet.
      }
      await new Promise((resolve) => setTimeout(resolve, 1000));
    }
    location.replace("/");
  }
</script>

<div class="setup">
  <h1>{changing ? t("Server settings") : t("Welcome to Phototek")}</h1>
  {#if restarting}
    <p class="dim">{t("Phototek starts with these settings…")}</p>
    <progress></progress>
  {:else}
    {#if !changing}
      <p class="dim">{t("Phototek runs on your NAS. Choose the folder that holds your photos.")}</p>
    {/if}

    <section>
      <h2>{t("Photo folder")}</h2>
      {#if info}
        <div class="browser">
          <div class="where">
            {#if info.parent}
              <button class="link" onclick={() => info?.parent && browse(info.parent)}>‹ {t("Back")}</button>
            {/if}
            <span>{shown(info.path)}</span>
          </div>
          <ul>
            {#each info.folders as folder (folder.path)}
              <li class:chosen={library === folder.path}>
                <button class="pick" onclick={() => (library = folder.path)}>
                  <span class="radio" aria-hidden="true"></span>
                  {folder.name}
                </button>
                <button class="open" onclick={() => browse(folder.path)} aria-label={t("Open {name}", { name: folder.name })}
                  >›</button
                >
              </li>
            {:else}
              <li class="empty">{t("No folders here.")}</li>
            {/each}
          </ul>
        </div>
        <p class="chosen-path">
          {library ? t("Photos from: {folder}", { folder: shown(library) }) : t("No folder chosen yet.")}
        </p>
      {/if}
    </section>

    <section>
      <h2>{t("Password")}</h2>
      {#if changing && info?.hasPassword}
        <label class="check"><input type="checkbox" bind:checked={keepPassword} /> {t("Keep the current password")}</label>
      {/if}
      {#if !(changing && keepPassword && info?.hasPassword)}
        <input type="password" bind:value={password} placeholder={t("None: anyone at home can see the photos")} />
        <p class="note">{t("Asked by browsers and the apps. Recommended if guests use your Wi-Fi.")}</p>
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
      <button class="primary" disabled={!library} onclick={save}>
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
