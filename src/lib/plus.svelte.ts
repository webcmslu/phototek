// Phototek Plus: the one-time purchase that unlocks, in the phone app,
// backing up the phone, freeing up space and memories (src-tauri/src/mobile.rs,
// plugins/photos Store.swift / Store.kt). The computers, browsers and TVs
// don't ask for it.
//
// The store keeps the purchase; what it last said is remembered here too, so
// the phone app works offline and opens unlocked without waiting.
import { invoke } from "@tauri-apps/api/core";
import { inPhoneApp } from "./platform";

/** What Plus unlocks, to say why the sheet opened. */
export type PlusFeature = "backup" | "memories";

interface Status {
  available: boolean;
  price?: string | null;
  owned: boolean;
}

interface Purchase {
  owned: boolean;
  pending: boolean;
}

const KEY = "phototek.plus";

function remembered(): boolean {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

function remember(owned: boolean) {
  try {
    localStorage.setItem(KEY, owned ? "1" : "0");
  } catch {
    // Asked again at the next start.
  }
}

export const plus = $state({
  owned: remembered(),
  /** The store's price, e.g. "9,99 €"; null until known or without a store. */
  price: null as string | null,
  /** False when the store can't be reached or doesn't offer it. */
  available: false,
  /** The sheet, open for this feature. */
  sheet: null as PlusFeature | null,
  /** Waiting for a parent's approval or a payment. */
  pending: false,
});

/** Asks the store (at start, and when the sheet opens). */
export async function refreshPlus(): Promise<void> {
  if (!inPhoneApp) return;
  try {
    const status = await invoke<Status>("plus_status");
    plus.available = status.available;
    plus.price = status.price ?? null;
    // A store that can't say (offline) keeps what it said last; a refund
    // shows as not owned once it answers.
    if (status.available || status.owned) {
      plus.owned = status.owned;
      remember(status.owned);
    }
  } catch {
    plus.available = false;
  }
}

/** True where `feature` may be used; else opens the sheet and returns false. */
export function hasPlus(feature: PlusFeature): boolean {
  if (!inPhoneApp || plus.owned) return true;
  plus.sheet = feature;
  void refreshPlus();
  return false;
}

function settle(purchase: Purchase) {
  plus.pending = purchase.pending;
  if (purchase.owned) {
    plus.owned = true;
    remember(true);
    plus.sheet = null;
  }
}

/** Resolves with whether it is owned now; throws the store's error. */
export async function buyPlus(): Promise<boolean> {
  settle(await invoke<Purchase>("plus_buy"));
  return plus.owned;
}

export async function restorePlus(): Promise<boolean> {
  settle(await invoke<Purchase>("plus_restore"));
  return plus.owned;
}
