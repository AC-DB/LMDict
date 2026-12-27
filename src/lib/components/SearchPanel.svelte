<script lang="ts">
  import SearchBox from "./SearchBox.svelte";
  import type { PackStatus, SearchResult } from "../types";

  let {
    status,
    hasSelection,
    onSelect,
    onSettings,
    onToast,
  }: {
    status: PackStatus | null;
    hasSelection: boolean;
    onSelect: (result: SearchResult) => void;
    onSettings: () => void;
    onToast: (message: string) => void;
  } = $props();
</script>

<aside class="search-panel">
  <header class="brand">
    <div>
      <p class="eyebrow">离线英汉词典</p>
      <h1>LMDict</h1>
    </div>
    <div class="brand-actions">
      {#if status}
        <span class="pack-badge">{status.entry_count.toLocaleString()} 词条</span>
      {/if}
      <button class="settings-button" type="button" onclick={onSettings}>
        资源
      </button>
    </div>
  </header>

  <SearchBox {hasSelection} {onSelect} {onToast} />
</aside>

<style>
  .search-panel {
    min-height: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    padding: 18px 14px 10px;
    border: 1px solid #cfdae2;
    border-radius: 14px;
    background: #fff;
    box-shadow: 0 10px 28px rgb(23 34 44 / 7%);
  }

  .brand {
    display: flex;
    align-items: end;
    justify-content: space-between;
    gap: 10px;
    padding: 0 4px 14px;
  }

  .brand-actions {
    display: flex;
    align-items: center;
    gap: 6px;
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

  .settings-button {
    padding: 5px 9px;
    border: 1px solid #b9cad5;
    border-radius: 8px;
    background: #f8fbfc;
    color: #2b6179;
    font-size: 0.74rem;
    cursor: pointer;
  }

  .settings-button:hover {
    border-color: #7fa8bc;
    background: #edf5f8;
  }

  @media (max-width: 760px) {
    .search-panel {
      padding: 13px 10px 7px;
    }

    .brand {
      padding-bottom: 9px;
    }

    h1 {
      font-size: 1.35rem;
    }

    .pack-badge {
      display: none;
    }
  }
</style>
