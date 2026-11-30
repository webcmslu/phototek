<!--
  On the public demo (the page served by demo-phototek.webcms.lu), a card
  that tells visitors where to get Phototek for their own photos. It can be
  closed for the visit.
-->
<script lang="ts">
  import { t } from "./i18n";

  const SITE = "https://phototek.webcms.lu";
  const KEY = "phototek.demoBannerClosed";

  let closed = $state(read());

  function read(): boolean {
    try {
      return sessionStorage.getItem(KEY) === "1";
    } catch {
      return false;
    }
  }

  function close() {
    closed = true;
    try {
      sessionStorage.setItem(KEY, "1");
    } catch {
      // Private window: it stays closed until the page reloads.
    }
  }
</script>

{#if !closed}
  <aside class="demo-banner" aria-label={t("Phototek demo")}>
    <div class="text">
      <strong>{t("You are looking at the Phototek demo.")}</strong>
      <span>{t("Free for Mac, Windows and Linux, with your own photos, on your own disk or NAS.")}</span>
    </div>
    <a class="get" href={SITE} target="_blank" rel="noopener">{t("Get Phototek")}</a>
    <button class="close" onclick={close} aria-label={t("Close")} title={t("Close")}>
      <svg viewBox="0 0 20 20" width="16" height="16" aria-hidden="true"><path d="m5 5 10 10M15 5 5 15" /></svg>
    </button>
  </aside>
{/if}

<style>
  .demo-banner {
    position: fixed;
    right: 16px;
    bottom: 16px;
    z-index: 90;
    max-width: min(440px, calc(100vw - 32px));
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 10px 12px 16px;
    background: #16213a;
    color: #fff;
    border-radius: 14px;
    box-shadow: 0 8px 28px rgb(0 0 0 / 0.28);
    font-size: 13px;
    line-height: 1.35;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .text span {
    opacity: 0.8;
  }
  .get {
    flex: none;
    background: #f2b134;
    color: #16213a;
    font-weight: 700;
    text-decoration: none;
    border-radius: 999px;
    padding: 8px 14px;
    white-space: nowrap;
  }
  .get:hover {
    background: #f6c357;
  }
  .close {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: none;
    border-radius: 999px;
    background: transparent;
    color: #fff;
    opacity: 0.7;
  }
  @media (hover: hover) {
    .close:hover {
      opacity: 1;
      background: rgb(255 255 255 / 0.12);
    }
  }
  .close path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }
</style>
