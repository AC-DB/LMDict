<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  import type { LookupResponse, SearchResult } from "../types";

  let {
    hasSelection,
    onSelect,
    onToast,
  }: {
    hasSelection: boolean;
    onSelect: (result: SearchResult) => void;
    onToast: (message: string) => void;
  } = $props();

  const SEARCH_DEBOUNCE_MS = 60;

  let inputElement = $state<HTMLInputElement>();
  let query = $state("");
  let results = $state<SearchResult[]>([]);
  let selectedIndex = $state(0);
  let loading = $state(false);
  let debounceTimer: ReturnType<typeof setTimeout> | undefined;
  let searchToken = 0;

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
      onToast("查询失败：" + String(reason));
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
    }, SEARCH_DEBOUNCE_MS);
  }

  function chooseResult(result: SearchResult) {
    onSelect(result);
    inputElement?.blur();
  }

  function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    const result = results[selectedIndex] ?? results[0];
    if (result) chooseResult(result);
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

  $effect(() => {
    inputElement?.focus();
    return () => {
      searchToken++;
      if (debounceTimer) clearTimeout(debounceTimer);
    };
  });
</script>

<div class="search-area">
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
          class={{ result: true, selected: index === selectedIndex }}
          onclick={() => chooseResult(result)}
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
    {:else if !hasSelection}
      <div class="empty-results">
        <strong>输入英文开始查词</strong>
        <span>支持精确词头、短语和前缀联想。</span>
      </div>
    {/if}
  </div>
</div>

<style>
  .search-area {
    min-height: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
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
    input {
      height: 42px;
    }
  }
</style>
