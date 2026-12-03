<!--
  The first screen of the TV app: the Phototek server to show (on the NAS,
  e.g. 192.168.1.20:8642), its password if it has one, the servers used
  before, or the demo.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import FolderPicker from "../lib/FolderPicker.svelte";
  import { errorText, t } from "../lib/i18n";
  import {
    DEMO_SERVER,
    forgetServer,
    listFolders,
    logIn,
    rememberFolderToken,
    savedServers,
    saveServer,
    serverUrl,
    type Server,
    type ServerFolder,
  } from "../lib/platform";
  import { focusFirst } from "./remote";

  interface Props {
    /** Told once the server answered; it opens the library. */
    onconnected: (server: Server) => Promise<void>;
    /** A server whose folders are shown straight away ("Folders" on the home screen). */
    base?: string | null;
  }
  let { onconnected, base = null }: Props = $props();

  /** The folders of a server with several, to choose one. */
  let choosing = $state<{ base: string; folders: ServerFolder[]; password: string } | null>(null);

  async function showFolders(url: string, typed: string): Promise<boolean> {
    const folders = (await listFolders(url).catch(() => null))?.folders ?? [];
    if (folders.length < 2) return false;
    choosing = { base: url, folders, password: typed };
    setTimeout(focusFirst);
    return true;
  }

  onMount(() => {
    if (base) void showFolders(base, "");
  });

  async function openFolder(server: Server) {
    busy = true;
    error = null;
    try {
      rememberFolderToken(server.url, server.token);
      await onconnected(server);
      saveServer(server);
    } catch (e) {
      error = e instanceof Error ? e.message : errorText(e);
    } finally {
      busy = false;
    }
  }

  let address = $state("");
  let password = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);
  let servers = $state(savedServers());

  /** Removes a saved server (a try, an old address) from the list. */
  function forget(entry: Server) {
    forgetServer(entry.url);
    servers = savedServers();
    setTimeout(focusFirst);
  }

  async function connect(url: string, typedPassword: string | null, known?: Server) {
    busy = true;
    error = null;
    try {
      if (!known && (await showFolders(url, typedPassword ?? ""))) return;
      const token = typedPassword === null ? (known?.token ?? null) : await logIn(url, typedPassword);
      const server = { url, token, name: known?.name };
      await onconnected(server);
      saveServer(server);
    } catch (e) {
      const message = e instanceof Error ? e.message : errorText(e);
      error =
        message === "wrong password"
          ? t("Wrong password.")
          : t("Can't reach the Phototek server at {address}: {message}", { address: url, message });
    } finally {
      busy = false;
    }
  }

  /** The remote's Back: from a server's folders to its address. False when there is nothing to go back to. */
  export function back(): boolean {
    if (!choosing) return false;
    if (!address.trim()) address = choosing.base.replace(/^https?:\/\//, "").replace(/\/$/, "");
    choosing = null;
    error = null;
    setTimeout(focusFirst);
    return true;
  }
</script>

<div class="connect">
  <h1>Phototek</h1>
  <p class="lead">{t("Your photos, from the Phototek server on your NAS.")}</p>

  {#if choosing}
    <div class="tv-folders">
      <FolderPicker
        base={choosing.base}
        folders={choosing.folders}
        password={choosing.password}
        onopen={(server) => openFolder(server)}
        oncancel={() => ((choosing = null), setTimeout(focusFirst))}
      />
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
  {:else}
  <form
    onsubmit={(event) => {
      event.preventDefault();
      if (address.trim()) connect(serverUrl(address), password);
    }}
  >
    <label>
      <span>{t("Server address")}</span>
      <input data-focus bind:value={address} placeholder="192.168.1.20:8642" autocapitalize="off" spellcheck="false" />
    </label>
    <label>
      <span>{t("Password, if it has one")}</span>
      <input data-focus type="password" bind:value={password} />
    </label>
    <button data-focus class="primary" type="submit" disabled={busy}>{busy ? t("Connecting…") : t("Connect")}</button>
  </form>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="others">
    {#each servers as server (server.url)}
      <span class="saved">
        <button data-focus onclick={() => connect(server.url, null, server)} disabled={busy}>
          {server.name ?? server.url}
        </button>
        <button
          data-focus
          class="forget"
          onclick={() => forget(server)}
          disabled={busy}
          aria-label={t("Remove {name} from recent libraries", { name: server.name ?? server.url })}
        >×</button>
      </span>
    {/each}
    {#if !servers.some((server) => server.url === DEMO_SERVER)}
      <button data-focus onclick={() => connect(DEMO_SERVER, "")} disabled={busy}>{t("Try the demo")}</button>
    {/if}
  </div>
  {/if}
</div>

<style>
  .connect {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 140px;
  }

  h1 {
    margin: 0;
    font-size: 72px;
  }

  .lead {
    margin: 8px 0 48px;
    color: var(--text-dim);
  }

  form {
    display: grid;
    gap: 22px;
    width: 760px;
  }

  label {
    display: grid;
    gap: 8px;
    color: var(--text-dim);
  }

  input {
    padding: 16px 20px;
    border: 2px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  button {
    padding: 16px 32px;
    border: none;
    border-radius: 14px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  button.primary {
    background: var(--accent);
    color: var(--accent-text);
  }

  /* Margins, not flex gap: LG TVs of 2020 (Chromium 68) have no gap in flexbox. */
  .others {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    margin: 38px -10px -10px;
  }

  .others > * {
    margin: 10px;
  }

  /* A saved server and its × to remove it, as one pill. */
  .saved {
    display: flex;
  }

  .saved > button:first-child {
    border-radius: 14px 0 0 14px;
  }

  .forget {
    margin-left: 2px;
    padding: 16px 22px;
    border-radius: 0 14px 14px 0;
    color: var(--text-dim);
  }

  .error {
    margin: 24px 0 0;
    color: var(--danger);
  }

  /* The folder list, at TV size. */
  .tv-folders {
    width: 760px;
  }

  .tv-folders :global(h2) {
    font-size: 32px;
  }

  .tv-folders :global(li button),
  .tv-folders :global(input) {
    padding: 20px 28px;
    border-width: 2px;
    border-radius: 14px;
    font-size: 30px;
  }

  .tv-folders :global(.folders) {
    width: 100%;
  }
</style>
