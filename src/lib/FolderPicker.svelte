<!--
  The photo folders of a Phototek server, to choose one: on the server's
  home page in a browser, and in the apps after connecting (and from the
  "‹ Folders" button). A lock marks those with a password, asked when one
  is chosen. See src-tauri/server/src/setup.rs.
-->
<script lang="ts">
  import { errorText, t } from "./i18n";
  import { folderToken, folderUrl, logIn, type Server, type ServerFolder } from "./platform";

  interface Props {
    /** The server's own address (`""` for the page's own). */
    base: string;
    folders: ServerFolder[];
    /** Typed when connecting: tried first on a folder with a password. */
    password?: string;
    /** The folder last opened, marked. */
    current?: string | null;
    /** A folder whose password is asked straight away. */
    ask?: ServerFolder | null;
    /** Told the chosen folder, logged in to. */
    onopen: (server: Server, folder: ServerFolder) => void;
    oncancel?: () => void;
  }
  let { base, folders, password = "", current = null, ask = null, onopen, oncancel }: Props = $props();

  /** The folder whose password is asked. */
  let asking = $state<ServerFolder | null>(null);
  // Asked when the folder list opens, or when a remembered login failed.
  $effect(() => {
    if (ask) asking = ask;
  });
  let typed = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function choose(folder: ServerFolder) {
    error = null;
    const url = folderUrl(base, folder.id);
    if (!folder.locked) return onopen({ url, token: null, name: folder.name }, folder);
    // Logged in to before.
    const known = folderToken(url);
    if (known) return onopen({ url, token: known, name: folder.name }, folder);
    // The password typed when connecting may be this folder's.
    if (password && asking === null) {
      busy = true;
      try {
        return onopen({ url, token: await logIn(url, password), name: folder.name }, folder);
      } catch {
        // Asked below.
      } finally {
        busy = false;
      }
    }
    asking = folder;
    typed = "";
  }

  async function submit() {
    if (!asking) return;
    busy = true;
    error = null;
    const url = folderUrl(base, asking.id);
    try {
      onopen({ url, token: await logIn(url, typed), name: asking.name }, asking);
    } catch (e) {
      const message = e instanceof Error ? e.message : errorText(e);
      error = message === "wrong password" ? t("Wrong password.") : message;
    } finally {
      busy = false;
    }
  }
</script>

<div class="folders">
  {#if asking}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <h2>{asking.name}</h2>
      <label>
        <span>{t("Password")}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input data-focus type="password" bind:value={typed} autocomplete="current-password" autofocus required />
      </label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="buttons">
        <button data-focus type="button" class="link" onclick={() => ((asking = null), (error = null))}>
          {t("Back")}
        </button>
        <button data-focus type="submit" class="primary" disabled={busy}>{busy ? t("Opening…") : t("Open")}</button>
      </div>
    </form>
  {:else}
    <h2>{t("Choose a folder")}</h2>
    <ul>
      {#each folders as folder (folder.id)}
        <li>
          <button data-focus class:current={folder.id === current} onclick={() => choose(folder)} disabled={busy}>
            <span class="name">{folder.name}</span>
            {#if folder.locked}
              <svg viewBox="0 0 16 16" width="16" height="16" aria-label={t("Password")}>
                <rect x="3.5" y="7" width="9" height="7" rx="1.5" />
                <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
              </svg>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if oncancel}
      <button data-focus class="link cancel" onclick={oncancel}>{t("Cancel")}</button>
    {/if}
  {/if}
</div>

<style>
  .folders {
    width: 420px; /* for browsers without min(), such as LG TVs of 2020 */
    max-width: 100%;
    width: min(420px, 100%);
    margin: 0 auto;
    text-align: left;
  }

  h2 {
    margin: 0 0 12px;
    font-size: 15px;
    font-weight: 650;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 8px;
  }

  li button {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: 16px;
    text-align: left;
    cursor: pointer;
  }
  /* Margins, not flex gap: LG TVs of 2020 (Chromium 68) have no gap in flexbox. */
  li button > * + * {
    margin-left: 12px;
  }

  li button:hover,
  li button:focus-visible {
    background: var(--surface-hover);
  }

  li button.current {
    border-color: var(--accent);
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  svg {
    flex: none;
    fill: none;
    stroke: var(--text-dim);
    stroke-width: 1.4;
  }

  form {
    display: grid;
    gap: 12px;
  }

  label {
    display: grid;
    gap: 6px;
    font-size: 13px;
    color: var(--text-dim);
  }

  input {
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: 16px;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
  }
  .buttons > * + * {
    margin-left: 12px;
  }

  .primary {
    padding: 8px 18px;
    border: none;
    border-radius: 8px;
    background: var(--accent);
    color: #fff;
    font: inherit;
    cursor: pointer;
  }

  .link {
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
  }

  .cancel {
    margin-top: 12px;
  }

  .error {
    margin: 8px 0 0;
    color: var(--danger);
    font-size: 13px;
  }
</style>
