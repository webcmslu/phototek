<!--
  One photo or video full screen on the TV. Left and right move through the
  listing, OK shows or hides when it was taken (or pauses a video), Play
  starts a slideshow. The preview shows at once, the full photo once loaded.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { photoUrl, thumbUrl, turnedWrong, uprightPhotoUrl, type PhotoItem } from "../lib/api";
  import EditedImage from "../lib/EditedImage.svelte";
  import { NO_EDIT } from "../lib/edit";
  import { locale, t } from "../lib/i18n";

  interface Props {
    photos: (index: number) => Promise<PhotoItem | null>;
    total: number;
    start: number;
  }
  let { photos, total, start }: Props = $props();

  const SLIDE_MS = 5000;
  /** Where the remote has moved to; `shownIndex` once its photo is ready. */
  let index = $state(0);
  let shownIndex = $state(0);
  /** A move waits for its photo: a spinner, so the wait reads as loading. */
  let waiting = $state(false);
  let waitTimer: ReturnType<typeof setTimeout> | null = null;
  let photo = $state<PhotoItem | null>(null);
  /** The full-size photo, once it has loaded. */
  let full = $state<string | null>(null);
  let info = $state(true);
  let playing = $state(false);
  let video = $state<HTMLVideoElement | null>(null);
  let timer: ReturnType<typeof setTimeout> | null = null;
  let infoTimer: ReturnType<typeof setTimeout> | null = null;

  // Only `start` counts: show() reads `index` and other state, which would
  // otherwise re-run this on every move and bring back the first photo.
  $effect(() => {
    const at = start;
    untrack(() => show(at));
  });

  /** Resolves once `url` is loaded and decoded (or failed), or after `limit` ms. */
  const ready = new Map<string, Promise<void>>();
  function load(url: string, limit = Infinity): Promise<void> {
    let promise = ready.get(url);
    if (!promise) {
      promise = new Promise<void>((resolve) => {
        const image = new Image();
        image.onload = () => image.decode().then(resolve, resolve);
        image.onerror = () => resolve();
        image.src = url;
      });
      ready.set(url, promise);
    }
    return limit === Infinity
      ? promise
      : Promise.race([promise, new Promise<void>((resolve) => setTimeout(resolve, limit))]);
  }

  /** Starts loading the preview of the photo at `at`. */
  function preload(at: number) {
    if (at < 0 || at >= total) return;
    void photos(at).then((item) => {
      if (item && !item.video) void load(thumbUrl(item.fingerprint, "preview"));
    });
  }

  // Full-size photos come only once the remote rests on one. A camera's
  // 20 MP photo takes the TV most of a second to decode: loading the
  // neighbours' too kept it busy, and moves waited behind them.
  const FULL_AFTER_MS = 700;

  let fullTimer: ReturnType<typeof setTimeout> | null = null;

  // The photo on screen stays until the next one's preview is ready: on a TV
  // (slow to load and decode), switching at once showed black first.
  async function show(at: number) {
    index = Math.max(0, Math.min(at, total - 1));
    const wanted = index;
    if (!waitTimer && photo) waitTimer = setTimeout(() => (waiting = true), 400);
    const found = await photos(wanted);
    if (wanted !== index || !found) return;
    if (!found.video) await load(thumbUrl(found.fingerprint, "preview"), 1500);
    if (wanted !== index) return;
    if (waitTimer) clearTimeout(waitTimer);
    waitTimer = null;
    waiting = false;
    photo = found;
    shownIndex = wanted;
    full = null;
    if (fullTimer) clearTimeout(fullTimer);
    if (!found.video) {
      fullTimer = setTimeout(() => {
        const url = uprightPhotoUrl(found.fingerprint);
        const image = new Image();
        image.onload = () =>
          image
            .decode()
            .catch(() => {})
            .then(() => {
              if (photo?.fingerprint !== found.fingerprint) return;
              // Still on its side (a server from before `upright`): the
              // upright preview stays.
              if (!turnedWrong(found, image)) full = url;
            });
        image.src = url;
      }, FULL_AFTER_MS);
    }
    preload(wanted + 1);
    preload(wanted - 1);
    showInfoAWhile();
    if (playing) schedule();
  }

  function showInfoAWhile() {
    info = true;
    if (infoTimer) clearTimeout(infoTimer);
    infoTimer = setTimeout(() => (info = false), 3500);
  }

  function schedule() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      if (index < total - 1) show(index + 1);
      else playing = false;
    }, SLIDE_MS);
  }

  function togglePlay() {
    playing = !playing;
    if (playing) schedule();
    else if (timer) clearTimeout(timer);
  }

  /** The remote's keys; false for those the app handles (Back). */
  export function handleKey(key: string): boolean {
    switch (key) {
      case "left":
        if (index > 0) show(index - 1);
        return true;
      case "right":
        if (index < total - 1) show(index + 1);
        return true;
      case "ok":
        if (photo?.video && video) {
          if (video.paused) video.play();
          else video.pause();
        } else if (info) {
          info = false;
        } else {
          showInfoAWhile();
        }
        return true;
      case "play":
      case "pause":
      case "playPause":
        togglePlay();
        return true;
      case "up":
      case "down":
        return true;
    }
    return false;
  }

  $effect(() => () => {
    if (timer) clearTimeout(timer);
    if (infoTimer) clearTimeout(infoTimer);
    if (waitTimer) clearTimeout(waitTimer);
    if (fullTimer) clearTimeout(fullTimer);
  });

  // Spelled out: Chromium 68 (LG TVs of 2020) ignores dateStyle/timeStyle.
  // UTC: photo dates are wall-clock times encoded as UTC (lib/api.ts).
  const dateFormat = new Intl.DateTimeFormat(locale, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit",
    timeZone: "UTC",
  });
</script>

<div class="viewer">
  {#if photo}
    {#if photo.video}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={video} src={photoUrl(photo.fingerprint)} autoplay></video>
    {:else}
      <!-- One image for every photo: a new one stays hidden until it has
           measured its box, a black frame on each move. The source changes
           only once the photo is loaded (show), so none shows half drawn. -->
      <EditedImage
        src={thumbUrl(photo.fingerprint, "preview")}
        edit={photo.edit ?? NO_EDIT}
        width={photo.width}
        height={photo.height}
        fit="contain"
      />
      <!-- The full size fades in over the preview: swapped at once, the TV
           showed a jolt (and at times a blank frame while it decoded). -->
      {#if full}
        <div class="layer" in:fade={{ duration: 400 }}>
          <EditedImage
            src={full}
            edit={photo.edit ?? NO_EDIT}
            width={photo.width}
            height={photo.height}
            fit="contain"
          />
        </div>
      {/if}
    {/if}
    <div class="info" class:shown={info}>
      <span>{dateFormat.format(new Date(photo.sortDate))}</span>
      <span class="position">
        {#if playing}▶ {/if}{shownIndex + 1} / {total}
      </span>
    </div>
    {#if waiting}
      <div class="spinner" aria-hidden="true"></div>
    {/if}
    {#if info}
      <p class="hint">{t("◀ ▶ to move · OK for details · ▶︎❙❙ for a slideshow")}</p>
    {/if}
  {/if}
</div>

<style>
  .layer {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    left: 0;
  }

  .spinner {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 72px;
    height: 72px;
    margin: -36px 0 0 -36px;
    border: 6px solid rgb(255 255 255 / 0.3);
    border-top-color: #fff;
    border-radius: 50%;
    /* A dark disc around it, so it shows on a bright sky too. */
    box-shadow: 0 0 0 22px rgb(0 0 0 / 0.5);
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .viewer {
    position: relative;
    width: 100%;
    height: 100%;
    background: #000;
  }

  video {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .info {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    justify-content: space-between;
    padding: 80px 96px 48px;
    background: linear-gradient(transparent, rgb(0 0 0 / 0.7));
    color: #fff;
    font-size: 28px;
    opacity: 0;
    transition: opacity 0.4s;
  }

  .info.shown {
    opacity: 1;
  }

  .position {
    color: rgb(255 255 255 / 0.75);
  }

  .hint {
    position: absolute;
    top: 40px;
    left: 0;
    right: 0;
    margin: 0;
    text-align: center;
    color: rgb(255 255 255 / 0.85);
    font-size: 22px;
    text-shadow: 0 1px 6px rgb(0 0 0 / 0.9);
  }
</style>
