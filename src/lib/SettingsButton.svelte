<!--
  The ⚙ button and the Settings window: how slideshows run, and whether
  faces are searched to group photos by person.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import {
    contentStatus,
    disableContent,
    disableFaces,
    enableContent,
    enableFaces,
    facesStatus,
    onContentDownload,
    onFacesDownload,
    removeLibraryThumbs,
    setPreviewLimit,
    storageUse,
    type FacesStatus,
    type StorageUse,
  } from "./api";
  import { inBrowser, inPhoneApp, noDesktop, server } from "./platform";
  import PhoneBackup from "./PhoneBackup.svelte";
  import { formatBytes } from "./format";
  import { chooseLanguage, errorText, languageChoice, LANGUAGES, t, type LanguageChoice } from "./i18n";
  import type { Order } from "./api";
  import { ORDERS, saveSettings, settings, SLIDE_SECONDS, TRANSITIONS, type Transition } from "./settings.svelte";

  interface Props {
    /** Told when face grouping was switched on or off. */
    onfaceschange?: () => void;
  }
  let { onfaceschange }: Props = $props();

  let open = $state(false);
  let faces = $state<FacesStatus | null>(null);
  /** Bytes received while the models download; `null` when not downloading. */
  let received = $state<number | null>(null);
  let error = $state<string | null>(null);
  /** Search by content (what photos show), and its download, as for the faces. */
  let content = $state<FacesStatus | null>(null);
  let contentReceived = $state<number | null>(null);
  /** In a browser, on a server whose settings are chosen in the browser (NAS packages). */
  let serverSettings = $state(false);
  onMount(() => {
    if (inBrowser)
      fetch("/api/setup")
        .then((response) => (serverSettings = response.ok))
        .catch(() => {});
  });
  /** On a Phototek server, these are set on the server, not here. */
  const onServer = $derived(open && server() !== null);

  onMount(() => {
    const unlisten = onFacesDownload((bytes) => {
      if (received !== null) received = bytes;
    });
    const unlistenContent = onContentDownload((bytes) => {
      if (contentReceived !== null) contentReceived = bytes;
    });
    return () => {
      unlisten.then((stop) => stop());
      unlistenContent.then((stop) => stop());
    };
  });

  // --- Storage: the thumbnails on this computer --------------------------------

  const GB = 1_000_000_000;
  /** The room previews may take, as offered; `null` keeps them all. */
  const PREVIEW_LIMITS = [null, 1 * GB, 2 * GB, 5 * GB, 10 * GB];
  let storage = $state<StorageUse | null>(null);
  /** Something is being deleted. */
  let freeing = $state(false);
  /** What was freed last, to say so. */
  let freed = $state<number | null>(null);
  /** The library whose "Remove" was clicked once, waiting for the second click. */
  let confirming = $state<string | null>(null);

  /** A library's name, with its parent folder when two have the same name ("Cristelle › Photos"). */
  function libraryLabel(library: { path: string | null; name: string }) {
    const twins = storage?.libraries.filter((other) => other.name === library.name).length ?? 0;
    const parent = library.path?.split(/[\\/]/).filter(Boolean).slice(-2, -1)[0];
    return twins > 1 && parent ? `${parent} › ${library.name}` : library.name;
  }

  async function loadStorage() {
    if (noDesktop) return;
    try {
      storage = await storageUse();
    } catch (e) {
      error = errorText(e);
    }
  }

  async function free(work: () => Promise<number>) {
    error = null;
    freeing = true;
    freed = null;
    try {
      freed = await work();
      storage = await storageUse();
    } catch (e) {
      error = errorText(e);
    } finally {
      freeing = false;
      confirming = null;
    }
  }

  function setLimit(value: string) {
    const limit = value === "" ? null : Number(value);
    if (storage) storage.previewLimit = limit;
    void free(() => setPreviewLimit(limit));
  }

  function removeThumbs(path: string) {
    if (confirming !== path) {
      confirming = path;
      return;
    }
    void free(() => removeLibraryThumbs(path));
  }

  async function show() {
    open = true;
    error = null;
    freed = null;
    confirming = null;
    void loadStorage();
    try {
      [faces, content] = await Promise.all([facesStatus(), contentStatus()]);
    } catch (e) {
      error = errorText(e);
    }
  }

  async function setContent(on: boolean) {
    error = null;
    try {
      if (on) {
        contentReceived = content?.downloaded ? null : 0;
        await enableContent();
      } else {
        await disableContent();
      }
      content = await contentStatus();
    } catch (e) {
      error = errorText(e);
      content = await contentStatus().catch(() => content);
    } finally {
      contentReceived = null;
    }
  }

  async function setFaces(on: boolean) {
    error = null;
    try {
      if (on) {
        received = faces?.downloaded ? null : 0;
        await enableFaces();
      } else {
        await disableFaces();
      }
      faces = await facesStatus();
      onfaceschange?.();
    } catch (e) {
      error = errorText(e);
      faces = await facesStatus().catch(() => faces);
    } finally {
      received = null;
    }
  }

  function setOrder(value: string) {
    settings.order = value as Order;
    saveSettings();
  }

  function setSeconds(value: string) {
    settings.slideSeconds = Number(value);
    saveSettings();
  }

  function setTransition(value: string) {
    settings.transition = value as Transition;
    saveSettings();
  }
</script>

<svelte:window onkeydown={(event) => open && event.key === "Escape" && (open = false)} />

<button class="settings-button" onclick={show} title={t("Settings")} aria-label={t("Settings")}>
  <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
    <circle cx="8" cy="8" r="2.2" />
    <path
      d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.15 1.15M11.45 11.45l1.15 1.15M3.4 12.6l1.15-1.15M11.45 4.55l1.15-1.15"
    />
    <circle cx="8" cy="8" r="4.6" />
  </svg>
</button>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={() => (open = false)}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="box" role="dialog" aria-modal="true" aria-label={t("Settings")} tabindex="-1" onclick={(event) => event.stopPropagation()}>
      <header>
        <h2>{t("Settings")}</h2>
        <button class="close" onclick={() => (open = false)} aria-label={t("Close")}>✕</button>
      </header>

      <section>
        <h3>{t("Language")}</h3>
        <label class="row">
          <span>{t("Language")}</span>
          <select
            value={languageChoice()}
            onchange={(event) => chooseLanguage(event.currentTarget.value as LanguageChoice)}
          >
            {#each Object.entries(LANGUAGES) as [value, label] (value)}
              <option {value}>{value === "system" ? t(label) : label}</option>
            {/each}
          </select>
        </label>
        <p class="note">{t("The app reloads in the language chosen.")}</p>
      </section>

      <section>
        <h3>{t("Photos")}</h3>
        <label class="row">
          <span>{t("Show photos")}</span>
          <select value={settings.order} onchange={(event) => setOrder(event.currentTarget.value)}>
            {#each Object.entries(ORDERS) as [value, label] (value)}
              <option {value}>{label}</option>
            {/each}
          </select>
        </label>
        <p class="note">{t("The Sort button above the photos changes it too.")}</p>
      </section>

      <section>
        <h3>{t("Slideshow")}</h3>
        <label class="row">
          <span>{t("Each photo stays")}</span>
          <select value={String(settings.slideSeconds)} onchange={(event) => setSeconds(event.currentTarget.value)}>
            {#each SLIDE_SECONDS as seconds (seconds)}
              <option value={String(seconds)}>{t("{n} seconds", { n: seconds })}</option>
            {/each}
          </select>
        </label>
        <label class="row">
          <span>{t("Transition")}</span>
          <select value={settings.transition} onchange={(event) => setTransition(event.currentTarget.value)}>
            {#each Object.entries(TRANSITIONS) as [value, label] (value)}
              <option {value}>{label}</option>
            {/each}
          </select>
        </label>
      </section>

      <section>
        <h3>{t("People")}</h3>
        <label class="row">
          <span>{t("Find faces and group photos by person")}</span>
          <input
            type="checkbox"
            role="switch"
            class="switch"
            checked={faces?.enabled ?? false}
            disabled={faces === null || received !== null || onServer}
            onchange={(event) => setFaces(event.currentTarget.checked)}
          />
        </label>
        {#if received !== null && faces}
          <progress value={received} max={faces.downloadBytes}></progress>
        {/if}
        <p class="note">
          {#if onServer}
            {t("Set on the Phototek server (PHOTOTEK_FACES).")}
          {:else}
            {t("Everything happens on this computer: no photo and no face leaves it.")}
            {#if faces && !faces.downloaded}
              {t("Switching it on downloads two model files ({size}) once.", { size: formatBytes(faces.downloadBytes) })}
            {:else if faces && !faces.enabled}
              {t("The people already found stay; no new faces are searched while it is off.")}
            {/if}
          {/if}
        </p>
      </section>

      <section>
        <h3>{t("Search")}</h3>
        <label class="row">
          <span>{t("Find what photos show: a beach, a dog, a birthday…")}</span>
          <input
            type="checkbox"
            role="switch"
            class="switch"
            checked={content?.enabled ?? false}
            disabled={content === null || contentReceived !== null || onServer}
            onchange={(event) => setContent(event.currentTarget.checked)}
          />
        </label>
        {#if contentReceived !== null && content}
          <progress value={contentReceived} max={content.downloadBytes}></progress>
        {/if}
        <p class="note">
          {#if onServer}
            {t("Set on the Phototek server (PHOTOTEK_CONTENT).")}
          {:else}
            {t("Then type what you're looking for in the search box, in English, French or German.")}
            {t("Everything happens on this computer: no photo leaves it.")}
            {#if content && !content.downloaded}
              {t("Switching it on downloads a model file ({size}) once.", { size: formatBytes(content.downloadBytes) })}
            {/if}
          {/if}
        </p>
      </section>

      {#if !noDesktop}
        <section>
          <h3>{t("Storage")}</h3>
          {#if storage}
            <p class="note first">
              {t("Thumbnails take {size} on this computer: {grid} for the grid and {previews} for the larger previews shown when a photo is opened.", {
                size: formatBytes(storage.gridBytes + storage.previewBytes),
                grid: formatBytes(storage.gridBytes),
                previews: formatBytes(storage.previewBytes),
              })}
            </p>
            <label class="row">
              <span>{t("Room for previews")}</span>
              <select
                value={storage.previewLimit === null ? "" : String(storage.previewLimit)}
                disabled={freeing}
                onchange={(event) => setLimit(event.currentTarget.value)}
              >
                {#each PREVIEW_LIMITS as limit (limit)}
                  <option value={limit === null ? "" : String(limit)}>
                    {limit === null ? t("No limit") : formatBytes(limit)}
                  </option>
                {/each}
                {#if storage.previewLimit !== null && !PREVIEW_LIMITS.includes(storage.previewLimit)}
                  <option value={String(storage.previewLimit)}>{formatBytes(storage.previewLimit)}</option>
                {/if}
              </select>
            </label>
            <p class="note">
              {t("The previews not looked at for the longest time go first, and are made again from the original when needed. Those of the last week stay.")}
            </p>
            {#if storage.libraries.length > 0}
              <ul class="libraries">
                {#each storage.libraries as library (library.path ?? library.name)}
                  <li>
                    <span class="library" title={library.path ?? ""}>
                      <strong>{libraryLabel(library) || t("Unknown library")}</strong>
                      <span class="dim">{t("{n} photos", { n: library.photos.toLocaleString() })} · {formatBytes(library.bytes)}</span>
                    </span>
                    {#if library.open}
                      <span class="dim">{t("Open now")}</span>
                    {:else if library.path && library.ownBytes > 0}
                      <button
                        class="remove"
                        class:confirm={confirming === library.path}
                        disabled={freeing}
                        onclick={() => removeThumbs(library.path!)}
                      >
                        {confirming === library.path
                          ? t("Free {size}?", { size: formatBytes(library.ownBytes) })
                          : t("Remove")}
                      </button>
                    {/if}
                  </li>
                {/each}
              </ul>
              <p class="note">{t("A library's thumbnails are made again the next time it is opened.")}</p>
            {/if}
            {#if freeing}
              <p class="note">{t("Freeing room…")}</p>
            {:else if freed !== null}
              <p class="note" role="status">{t("{size} freed.", { size: formatBytes(freed) })}</p>
            {/if}
          {:else}
            <p class="note first">{t("Measuring…")}</p>
          {/if}
        </section>
      {/if}

      {#if serverSettings}
        <section>
          <h3>{t("Server")}</h3>
          <p class="note">{t("The photo folder, the password, people and search.")}</p>
          <a class="server-settings" href="/?setup">{t("Server settings…")}</a>
        </section>
      {/if}

      {#if inPhoneApp && server()}
        <PhoneBackup />
      {/if}

      {#if error}
        <p class="error" role="alert">{error}</p>
      {/if}
    </div>
  </div>
{/if}

<style>
  .server-settings {
    color: var(--accent);
    font-size: 13px;
  }

  .settings-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 28px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
    color: var(--text);
    cursor: pointer;
  }

  .settings-button:hover {
    background: var(--surface-hover);
  }

  .settings-button svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }

  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgb(0 0 0 / 0.45);
  }

  .box {
    width: min(440px, calc(100vw - 32px));
    max-height: calc(100dvh - 32px - var(--safe-top) - var(--safe-bottom));
    overflow-y: auto;
    border-radius: 14px;
    background: var(--surface);
    box-shadow: 0 8px 32px rgb(0 0 0 / 0.18);
    color: var(--text);
    outline: none;
    text-align: left;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 16px 12px 20px;
    border-bottom: 1px solid var(--border);
  }

  h2 {
    margin: 0;
    font-size: 16px;
    font-weight: 650;
  }

  .close {
    width: 26px;
    height: 26px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: none;
    color: var(--text-dim);
    font-size: 14px;
    cursor: pointer;
  }

  .close:hover {
    background: var(--surface-hover);
  }

  section {
    padding: 14px 20px 16px;
  }

  section + section {
    border-top: 1px solid var(--border);
  }

  h3 {
    margin: 0 0 8px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-dim);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 34px;
    font-size: 13px;
  }

  select {
    padding: 4px 8px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }

  .switch {
    appearance: none;
    position: relative;
    flex: none;
    width: 36px;
    height: 20px;
    margin: 0;
    border-radius: 999px;
    background: var(--border);
    cursor: pointer;
    transition: background 0.15s;
  }

  .switch::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.3);
    transition: transform 0.15s;
  }

  .switch:checked {
    background: var(--accent);
  }

  .switch:checked::after {
    transform: translateX(16px);
  }

  .switch:disabled {
    opacity: 0.5;
    cursor: default;
  }

  progress {
    width: 100%;
    margin-top: 6px;
  }

  .note {
    margin: 6px 0 0;
    font-size: 12px;
    color: var(--text-dim);
  }

  .note.first {
    margin: 0 0 6px;
  }

  .libraries {
    margin: 10px 0 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 6px;
  }

  .libraries li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
  }

  .library {
    min-width: 0;
    display: grid;
  }

  .library strong {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dim {
    color: var(--text-dim);
    font-size: 12px;
  }

  .remove {
    flex: none;
    padding: 4px 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .remove.confirm {
    border-color: var(--danger);
    color: var(--danger);
  }

  .error {
    margin: 0;
    padding: 0 20px 16px;
    color: var(--danger);
    font-size: 12px;
    user-select: text;
    -webkit-user-select: text;
  }
</style>
