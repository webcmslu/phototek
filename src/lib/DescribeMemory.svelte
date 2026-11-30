<!--
  "Create a Memory Movie", as in Apple Photos: the user describes a memory
  ("Metz with Marie, summer 2023, with a sentimental song") and it plays.
  The backend reads the description without a language model (describe.rs):
  places, people, dates, things, event folders and the music's mood; the
  words it took are shown under the field. Three ideas come from the
  library's most photographed places and people.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import {
    describeMemory,
    memoryIdeas,
    todayDay,
    type Described,
    type Memory,
    type Sense,
  } from "./api";
  import { errorText, t } from "./i18n";
  import { unlockAudio } from "./memories";

  interface Props {
    libraryPath: string;
    onplay: (memory: Memory) => void;
    onclose: () => void;
  }
  let { libraryPath, onplay, onclose }: Props = $props();

  let text = $state("");
  let busy = $state(false);
  let ideas = $state<string[]>([]);
  let result = $state<Described | null>(null);
  let error = $state<string | null>(null);
  let field: HTMLInputElement | undefined = $state();

  onMount(() => {
    field?.focus();
    memoryIdeas(libraryPath)
      .then(({ places, years, people }) => {
        // A different pick each day.
        const day = todayDay();
        const pick = <T,>(list: T[], shift = 0) =>
          list.length ? list[(day + shift) % Math.min(list.length, 4)] : undefined;
        const out: string[] = [];
        const place = pick(places);
        if (place) out.push(t("Moments in {place}", { place }));
        const person = pick(people);
        if (person) out.push(t("{person} over the years", { person }));
        if (places.length > 1) {
          const index = (day + 1) % Math.min(places.length, 4);
          const other = places[index] === place ? places[(index + 1) % places.length] : places[index];
          const year = years[places.indexOf(other)];
          if (other && other !== place && year)
            out.push(t("{place} in {year}, with a gentle song", { place: other, year: String(year) }));
        }
        ideas = out;
      })
      .catch(() => (ideas = []));
  });

  async function create(description = text) {
    const wanted = description.trim();
    if (!wanted || busy) return;
    text = wanted;
    // Straight from the click or key, so the memory's music may play.
    unlockAudio();
    busy = true;
    error = null;
    result = null;
    try {
      const found = await describeMemory(libraryPath, wanted, todayDay());
      if (found.memory) onplay(found.memory);
      else result = found;
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  const SENSE_ICONS: Record<Sense, string> = {
    place: "📍",
    person: "👤",
    date: "📅",
    thing: "🔎",
    event: "📁",
    mood: "🎵",
  };

  const problem = $derived.by(() => {
    if (!result || result.memory) return null;
    if (result.understood.length === 0 || result.understood.every((part) => part.sense === "mood"))
      return t("Name a place, a person, a date or something in the photos.");
    if (result.needsContent)
      return t("Finding what the photos show needs search by content: turn it on in Settings.");
    return t("No photos match all of that. Try with fewer words.");
  });
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && !busy && onclose()} />

<div class="describe" role="dialog" aria-modal="true" aria-label={t("Create a Memory Movie")}>
  <button class="back" onclick={onclose} aria-label={t("Back")}>‹</button>

  <div class="heading">
    <h1>{t("Create a Memory Movie")}</h1>
    <p>{t("With just a description")}</p>
  </div>

  <div class="bottom">
    {#if ideas.length > 0 && !result && !busy}
      <div class="ideas">
        {#each ideas as idea (idea)}
          <button onclick={() => create(idea)}>{idea}</button>
        {/each}
      </div>
    {/if}

    {#if result}
      <div class="feedback" role="status">
        {#if result.understood.length > 0}
          <div class="understood">
            {#each result.understood as part, i (i)}
              <span class="part"><span aria-hidden="true">{SENSE_ICONS[part.sense]}</span> {part.text}</span>
            {/each}
          </div>
        {/if}
        {#if problem}<p>{problem}</p>{/if}
      </div>
    {/if}
    {#if error}<p class="feedback error" role="alert">{error}</p>{/if}

    <form
      class="field"
      class:busy
      onsubmit={(event) => {
        event.preventDefault();
        void create();
      }}
    >
      <span class="spark" aria-hidden="true">✨</span>
      <input
        bind:this={field}
        bind:value={text}
        placeholder={t("Describe a memory…")}
        aria-label={t("Describe a memory…")}
        enterkeyhint="go"
        autocomplete="off"
        disabled={busy}
        oninput={() => (result = null)}
      />
      <button type="submit" class="go" disabled={busy || !text.trim()} aria-label={t("Create")}>
        {busy ? "…" : "→"}
      </button>
    </form>
    <p class="hint">{t("For example: “Metz with Marie, summer 2023, with a sentimental song”")}</p>
  </div>
</div>

<style>
  .describe {
    position: fixed;
    inset: 0;
    z-index: 900;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    padding: calc(16px + var(--safe-top)) calc(16px + var(--safe-right)) calc(16px + var(--safe-bottom))
      calc(16px + var(--safe-left));
    color: #fff;
    background:
      radial-gradient(120% 80% at 0% 0%, #e9a66c 0%, transparent 60%),
      radial-gradient(120% 80% at 100% 45%, #b49ad8 0%, transparent 60%),
      radial-gradient(120% 70% at 0% 100%, #4d66c9 0%, transparent 65%),
      linear-gradient(170deg, #e7a36b 0%, #d58c9a 40%, #a88bd0 70%, #3d4fa8 100%);
    animation: rise 0.32s ease-out;
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(24px);
    }
  }

  .back {
    align-self: flex-start;
    width: 46px;
    height: 46px;
    border: 1px solid rgb(255 255 255 / 0.35);
    border-radius: 50%;
    background: rgb(255 255 255 / 0.18);
    color: #fff;
    font-size: 26px;
    line-height: 1;
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
  }

  .heading {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
    min-height: 0;
  }

  h1 {
    margin: 0;
    max-width: 12em;
    font-size: clamp(30px, 7vw, 46px);
    line-height: 1.1;
    font-weight: 800;
    text-shadow: 0 2px 18px rgb(0 0 0 / 0.12);
  }

  .heading p {
    margin: 14px 0 0;
    font-size: 13px;
    letter-spacing: 0.22em;
    text-transform: uppercase;
    opacity: 0.92;
  }

  .bottom {
    width: min(640px, 100%);
    margin: 0 auto;
    display: grid;
    gap: 10px;
  }

  .ideas {
    display: grid;
    justify-items: start;
    gap: 8px;
  }

  .ideas button,
  .part {
    border: none;
    border-radius: 22px;
    background: rgb(40 32 48 / 0.72);
    color: #fff;
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
  }

  .ideas button {
    max-width: 85%;
    padding: 12px 18px;
    font: inherit;
    font-size: 16px;
    text-align: left;
    animation: rise 0.4s ease-out backwards;
  }

  .ideas button:nth-child(2) {
    animation-delay: 0.06s;
  }

  .ideas button:nth-child(3) {
    animation-delay: 0.12s;
  }

  .feedback {
    padding: 12px 14px;
    border-radius: 16px;
    background: rgb(40 32 48 / 0.72);
    font-size: 14px;
  }

  .feedback p {
    margin: 0;
  }

  .feedback.error {
    margin: 0;
    color: #ffd2cc;
  }

  .understood {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 8px;
  }

  .understood:last-child {
    margin-bottom: 0;
  }

  .part {
    padding: 4px 10px;
    background: rgb(255 255 255 / 0.16);
    font-size: 13px;
  }

  .field {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 6px 6px 14px;
    border-radius: 30px;
    background: rgb(60 30 40 / 0.62);
    box-shadow:
      0 0 0 1px rgb(255 160 180 / 0.55),
      0 0 22px rgb(255 120 150 / 0.45);
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
  }

  .field.busy {
    animation: glow 1.2s ease-in-out infinite alternate;
  }

  @keyframes glow {
    to {
      box-shadow:
        0 0 0 1px rgb(190 170 255 / 0.7),
        0 0 30px rgb(160 140 255 / 0.6);
    }
  }

  .spark {
    font-size: 20px;
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 10px 0;
    border: none;
    background: none;
    color: #fff;
    font: inherit;
    font-size: 17px;
    outline: none;
  }

  input::placeholder {
    color: rgb(255 210 220 / 0.75);
  }

  .go {
    width: 42px;
    height: 42px;
    flex: none;
    border: none;
    border-radius: 50%;
    background: #fff;
    color: #3a2a48;
    font-size: 20px;
    font-weight: 700;
  }

  .go:disabled {
    opacity: 0.4;
  }

  .hint {
    margin: 0;
    padding: 0 8px;
    font-size: 12px;
    text-align: center;
    opacity: 0.85;
  }
</style>
