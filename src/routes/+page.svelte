<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  type SearchResult = {
    normalized: string;
    headword: string;
    entry_id: number;
  };

  type LookupResponse = {
    exact: SearchResult[];
    prefix: SearchResult[];
  };

  type PackStatus = {
    dictionary_id: string;
    entry_count: number;
    word_count: number;
    resource_count: number;
    html_block_count: number;
    audio_word_installed: boolean;
    audio_example_installed: boolean;
    packs_dir: string;
  };

  let inputElement = $state<HTMLInputElement>();
  let query = $state("");
  let results = $state<SearchResult[]>([]);
  let selectedIndex = $state(0);
  let loading = $state(false);
  let iframeSrc = $state("");
  let selectedWord = $state("");
  let toastMessage = $state("");
  let status = $state<PackStatus | null>(null);

  let debounceTimer: ReturnType<typeof setTimeout> | undefined;
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let searchToken = 0;

  function showToast(message: string) {
    toastMessage = message;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastMessage = "";
    }, 4500);
  }

  function mergeResults(response: LookupResponse): SearchResult[] {
    const seen = new Set<number>();
    const merged: SearchResult[] = [];
    for (const item of [...response.exact, ...response.prefix]) {
      if (!seen.has(item.entry_id)) {
        seen.add(item.entry_id);
        merged.push(item);
      }
    }
    return merged;
  }

  async function runSearch(value: string, token: number) {
    try {
      const response = await invoke<LookupResponse>("ld6_lookup", {
        query: value,
        limit: 30,
      });
      if (token !== searchToken) return;
      results = mergeResults(response);
      selectedIndex = 0;
    } catch (reason) {
      if (token !== searchToken) return;
      results = [];
      showToast("查询失败：" + String(reason));
    } finally {
      if (token === searchToken) loading = false;
    }
  }

  function handleInput() {
    const value = query.trim();
    const token = ++searchToken;
    selectedIndex = 0;
    if (debounceTimer) clearTimeout(debounceTimer);
    if (!value) {
      results = [];
      loading = false;
      return;
    }
    loading = true;
    debounceTimer = setTimeout(() => {
      void runSearch(value, token);
    }, 90);
  }

  function openResult(result: SearchResult) {
    selectedWord = result.headword;
    iframeSrc = "https://dict.localhost/entry/" + result.entry_id;
    inputElement?.blur();
  }

  function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    const result = results[selectedIndex] ?? results[0];
    if (result) {
      openResult(result);
    }
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown" && results.length > 0) {
      event.preventDefault();
      selectedIndex = (selectedIndex + 1) % results.length;
    } else if (event.key === "ArrowUp" && results.length > 0) {
      event.preventDefault();
      selectedIndex = (selectedIndex - 1 + results.length) % results.length;
    } else if (event.key === "Escape") {
      query = "";
      results = [];
      selectedIndex = 0;
      loading = false;
      searchToken++;
      if (debounceTimer) clearTimeout(debounceTimer);
    }
  }

  function handleMessage(event: MessageEvent) {
    if (event.origin !== "https://dict.localhost") return;
    const data = event.data as { type?: string; url?: string } | null;
    if (data?.type !== "dict-audio-error") return;
    const packName = data.url?.includes("/audio/exa/")
      ? "例句音频包"
      : "单词发音包";
    showToast("未安装或无法读取" + packName + "，请安装对应音频资源后重试。");
  }

  $effect(() => {
    inputElement?.focus();
  });

  $effect(() => {
    invoke<PackStatus>("ld6_pack_status")
      .then((value) => {
        status = value;
      })
      .catch((reason) => {
        showToast("基础包状态读取失败：" + String(reason));
      });

    window.addEventListener("message", handleMessage);
    return () => {
      window.removeEventListener("message", handleMessage);
      if (debounceTimer) clearTimeout(debounceTimer);
      if (toastTimer) clearTimeout(toastTimer);
    };
  });
</script>

<svelte:head>
  <title>LMDict · 朗文当代 6</title>
</svelte:head>

<main>
  <aside class="search-panel">
    <header class="brand">
      <div>
        <p class="eyebrow">离线英汉词典</p>
        <h1>LMDict</h1>
      </div>
      {#if status}
        <span class="pack-badge">{status.entry_count.toLocaleString()} 词条</span>
      {/if}
    </header>

    <form class="search-box" onsubmit={handleSubmit}>
      <span class="search-glyph" aria-hidden="true">⌕</span>
      <input
        bind:this={inputElement}
        bind:value={query}
        oninput={handleInput}
        onkeydown={handleKeydown}
        type="search"
        inputmode="search"
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        placeholder="输入英文单词或短语"
        aria-label="输入英文单词或短语"
      />
      {#if loading}
        <span class="loading-dot" aria-label="查询中"></span>
      {/if}
    </form>

    <div class="results" aria-live="polite">
      {#if results.length > 0}
        {#each results as result, index (result.entry_id)}
          <button
            type="button"
            class:selected={index === selectedIndex}
            class="result"
            onclick={() => openResult(result)}
            onmouseenter={() => {
              selectedIndex = index;
            }}
          >
            <span>{result.headword}</span>
            {#if result.normalized === result.headword.toLocaleLowerCase()}
              <small>词条</small>
            {/if}
          </button>
        {/each}
      {:else if query.trim() && !loading}
        <div class="empty-results">
          <strong>没有匹配词条</strong>
          <span>请检查拼写，或缩短到词头前缀再试。</span>
        </div>
      {:else if !iframeSrc}
        <div class="empty-results">
          <strong>输入英文开始查词</strong>
          <span>支持精确词头、短语和前缀联想。</span>
        </div>
      {/if}
    </div>
  </aside>

  <section class="viewer" aria-label="词条内容">
    {#if iframeSrc}
      <iframe title={selectedWord || "词条内容"} src={iframeSrc}></iframe>
    {:else}
      <div class="viewer-placeholder">
        <div class="book-mark" aria-hidden="true">Aa</div>
        <h2>朗文当代英语词典</h2>
        <p>输入英文词头，查看英文释义、中文解释、例句和图片。</p>
        <p>音频包安装后，词条中的发音按钮会直接播放本地音频。</p>
      </div>
    {/if}
  </section>
</main>

{#if toastMessage}
  <div class="toast" role="status">{toastMessage}</div>
{/if}

<style>
  :global(:root) {
    font-family:
      Inter, "Segoe UI", "Microsoft YaHei", system-ui, sans-serif;
    color: #17222c;
    background: #eaf0f3;
    font-synthesis: none;
    text-rendering: optimizeLegibility;
  }

  :global(body) {
    margin: 0;
    min-width: 320px;
    min-height: 100vh;
    overflow: hidden;
  }

  button,
  input {
    font: inherit;
  }

  main {
    height: 100vh;
    display: grid;
    grid-template-columns: minmax(270px, 330px) minmax(0, 1fr);
    gap: 12px;
    padding: 12px;
    box-sizing: border-box;
  }

  .search-panel,
  .viewer {
    min-height: 0;
    overflow: hidden;
    border: 1px solid #cfdae2;
    border-radius: 14px;
    background: #fff;
    box-shadow: 0 10px 28px rgb(23 34 44 / 7%);
  }

  .search-panel {
    display: flex;
    flex-direction: column;
    padding: 18px 14px 10px;
  }

  .brand {
    display: flex;
    align-items: end;
    justify-content: space-between;
    gap: 10px;
    padding: 0 4px 14px;
  }

  .eyebrow {
    margin: 0 0 2px;
    color: #2c6f8a;
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  h1 {
    margin: 0;
    font-size: 1.65rem;
    letter-spacing: -0.04em;
  }

  .pack-badge {
    padding: 4px 8px;
    border: 1px solid #cbd7df;
    border-radius: 999px;
    color: #506674;
    font-size: 0.7rem;
    white-space: nowrap;
  }

  .search-box {
    position: relative;
    display: flex;
    align-items: center;
    margin-bottom: 10px;
  }

  .search-glyph {
    position: absolute;
    left: 12px;
    color: #66808f;
    font-size: 1.35rem;
    pointer-events: none;
  }

  input {
    width: 100%;
    height: 44px;
    padding: 0 42px 0 38px;
    border: 1px solid #bccbd5;
    border-radius: 11px;
    outline: none;
    background: #f9fbfc;
    color: #17222c;
    box-sizing: border-box;
    transition:
      border-color 0.15s,
      box-shadow 0.15s,
      background 0.15s;
  }

  input:focus {
    border-color: #2c7c9c;
    background: #fff;
    box-shadow: 0 0 0 3px rgb(44 124 156 / 14%);
  }

  .loading-dot {
    position: absolute;
    right: 13px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #2c7c9c;
    animation: pulse 0.9s ease-in-out infinite alternate;
  }

  .results {
    min-height: 0;
    flex: 1;
    overflow: auto;
    padding: 2px 2px 8px;
    scrollbar-width: thin;
  }

  .result {
    width: 100%;
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 10px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: #20303c;
    text-align: left;
    cursor: pointer;
  }

  .result span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .result small {
    color: #718794;
    font-size: 0.68rem;
    white-space: nowrap;
  }

  .result:hover,
  .result.selected {
    border-color: #c9d9e2;
    background: #eef5f8;
  }

  .empty-results {
    padding: 26px 12px;
    color: #687c89;
    text-align: center;
    font-size: 0.82rem;
    line-height: 1.65;
  }

  .empty-results strong {
    display: block;
    margin-bottom: 3px;
    color: #334754;
  }

  .viewer {
    display: grid;
    background: #fff;
  }

  iframe {
    width: 100%;
    height: 100%;
    border: 0;
    background: #fff;
  }

  .viewer-placeholder {
    align-self: center;
    justify-self: center;
    max-width: 460px;
    padding: 32px;
    color: #657a88;
    text-align: center;
    line-height: 1.7;
  }

  .viewer-placeholder h2 {
    margin: 14px 0 8px;
    color: #263b49;
    font-size: 1.5rem;
  }

  .viewer-placeholder p {
    margin: 5px 0;
  }

  .book-mark {
    width: 62px;
    height: 62px;
    display: grid;
    place-items: center;
    margin: 0 auto;
    border-radius: 17px;
    background: #2b778f;
    color: #fff;
    font-family: Georgia, "Times New Roman", serif;
    font-size: 1.45rem;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 24px;
    z-index: 20;
    max-width: min(520px, calc(100vw - 32px));
    padding: 11px 16px;
    border: 1px solid #d8b58b;
    border-radius: 10px;
    background: #fff8ed;
    color: #724914;
    box-shadow: 0 10px 30px rgb(44 33 17 / 18%);
    font-size: 0.84rem;
    transform: translateX(-50%);
  }

  @keyframes pulse {
    from {
      opacity: 0.35;
      transform: scale(0.8);
    }
    to {
      opacity: 1;
      transform: scale(1.15);
    }
  }

  @media (max-width: 760px) {
    :global(body) {
      overflow: auto;
    }

    main {
      height: 100dvh;
      grid-template-columns: 1fr;
      grid-template-rows: minmax(190px, 42vh) minmax(0, 1fr);
      gap: 8px;
      padding: 8px;
    }

    .search-panel {
      padding: 13px 10px 7px;
    }

    .brand {
      padding-bottom: 9px;
    }

    h1 {
      font-size: 1.35rem;
    }

    input {
      height: 42px;
    }

    .viewer-placeholder {
      padding: 20px;
    }
  }
</style>
