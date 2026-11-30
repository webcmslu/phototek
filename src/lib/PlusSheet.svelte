<!--
  Phototek Plus, in the phone app: what it unlocks, its price from the App
  Store or Google Play, Buy and Restore Purchase. Opens when a locked feature
  is chosen (plus.svelte.ts).
-->
<script lang="ts">
  import { errorText, t } from "./i18n";
  import { buyPlus, plus, restorePlus } from "./plus.svelte";

  let busy = $state(false);
  let error = $state<string | null>(null);
  /** After Restore found nothing. */
  let nothingToRestore = $state(false);

  const reason = $derived(
    plus.sheet === "memories"
      ? t("Memories are part of Phototek Plus.")
      : t("Backing up this phone is part of Phototek Plus."),
  );

  async function run(action: () => Promise<boolean>, restoring: boolean) {
    busy = true;
    error = null;
    nothingToRestore = false;
    try {
      const owned = await action();
      if (restoring && !owned) nothingToRestore = true;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  const close = () => {
    if (!busy) plus.sheet = null;
  };
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && close()} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={close}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-label={t("Phototek Plus")}
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
  >
    <button class="close" onclick={close} aria-label={t("Close")}>✕</button>
    <h2>{t("Phototek Plus")}</h2>
    <p class="reason">{reason}</p>

    <ul>
      <li>
        <strong>{t("Back up this phone")}</strong>
        <span>{t("Its photos and videos go to your NAS, each time the app opens.")}</span>
      </li>
      <li>
        <strong>{t("Free up space")}</strong>
        <span>{t("Remove from the phone what is safely on the NAS.")}</span>
      </li>
      <li>
        <strong>{t("Memories")}</strong>
        <span>{t("Trips and past years, played with music.")}</span>
      </li>
    </ul>
    <p class="note">{t("One payment, no subscription. Browsing your photos stays free.")}</p>

    {#if plus.pending}
      <p class="note" role="status">{t("Waiting for approval. Phototek Plus unlocks as soon as it is given.")}</p>
    {/if}
    {#if nothingToRestore}
      <p class="note" role="status">{t("No purchase of Phototek Plus was found for this account.")}</p>
    {/if}
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    <button class="buy" disabled={busy || !plus.available} onclick={() => run(buyPlus, false)}>
      {#if plus.price}
        {t("Unlock for {price}", { price: plus.price })}
      {:else if plus.available}
        {t("Unlock")}
      {:else}
        {t("The store can't be reached right now.")}
      {/if}
    </button>
    <button class="restore" disabled={busy} onclick={() => run(restorePlus, true)}>{t("Restore Purchase")}</button>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 1100;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    background: rgb(0 0 0 / 0.45);
    /* A bottom sheet runs to the screen's edge, under the home indicator. */
    padding: 0;
  }

  .sheet {
    position: relative;
    width: min(480px, 100vw);
    box-sizing: border-box;
    max-height: calc(100dvh - 24px - var(--safe-top));
    overflow-y: auto;
    padding: 28px 22px calc(20px + env(safe-area-inset-bottom));
    border-radius: 18px 18px 0 0;
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 -8px 32px rgb(0 0 0 / 0.2);
    outline: none;
  }

  @media (min-width: 600px) {
    .backdrop {
      align-items: center;
    }
    .sheet {
      border-radius: 18px;
      padding-bottom: 22px;
    }
  }

  .close {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 32px;
    height: 32px;
    border: none;
    border-radius: 50%;
    background: var(--surface-hover);
    color: var(--text-dim);
    font-size: 14px;
  }

  h2 {
    margin: 0;
    font-size: 24px;
  }

  .reason {
    margin: 6px 0 16px;
    color: var(--text-dim);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 12px;
  }

  li {
    display: grid;
    gap: 2px;
    padding-left: 26px;
    position: relative;
  }

  li::before {
    content: "✓";
    position: absolute;
    left: 0;
    top: 0;
    color: var(--accent);
    font-weight: 700;
  }

  li span,
  .note {
    font-size: 13px;
    color: var(--text-dim);
  }

  .note {
    margin: 16px 0 0;
  }

  .error {
    margin: 16px 0 0;
    color: var(--danger);
    font-size: 13px;
  }

  .buy,
  .restore {
    display: block;
    width: 100%;
    margin-top: 16px;
    padding: 14px;
    border-radius: 12px;
    font: inherit;
    font-weight: 600;
  }

  .buy {
    border: none;
    background: var(--accent);
    color: var(--accent-text);
    font-size: 16px;
  }

  .buy:disabled {
    opacity: 0.6;
  }

  .restore {
    margin-top: 8px;
    border: none;
    background: none;
    color: var(--accent);
  }
</style>
