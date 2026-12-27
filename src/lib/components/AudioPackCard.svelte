<script lang="ts">
  import { formatMegabytes, isPackInstalled } from "../audioPacks";
  import type {
    AudioInstallProgress,
    AudioPackOption,
    AudioPackType,
    BusyKind,
    PackStatus,
  } from "../types";

  let {
    pack,
    status,
    busyPack,
    busyKind,
    progress,
    confirmingRemove,
    onInstall,
    onRequestRemove,
    onConfirmRemove,
    onCancelRemove,
  }: {
    pack: AudioPackOption;
    status: PackStatus | null;
    busyPack: AudioPackType | null;
    busyKind: BusyKind;
    progress: AudioInstallProgress | null;
    confirmingRemove: boolean;
    onInstall: () => void;
    onRequestRemove: () => void;
    onConfirmRemove: () => void;
    onCancelRemove: () => void;
  } = $props();

  const installed = $derived(isPackInstalled(status, pack.packType));
  const isInstalling = $derived(
    busyKind === "install" && busyPack === pack.packType,
  );
  const isRemoving = $derived(
    busyKind === "remove" && busyPack === pack.packType,
  );
</script>

<article class="pack-card">
  <div class="pack-heading">
    <div>
      <h3>{pack.title}</h3>
      <p>{pack.description}</p>
    </div>
    <span class={{ "pack-state": true, installed }}>
      {status ? (installed ? "已安装" : "未安装") : "读取中"}
    </span>
  </div>

  <div class="pack-meta">
    <span>{formatMegabytes(pack.sizeBytes)}</span>
    {#if installed}
      <span>已从应用内副本启用</span>
    {:else}
      <span>点击安装后选择 .ldpack 文件</span>
    {/if}
  </div>

  {#if isInstalling}
    <div class="install-progress" aria-live="polite">
      <div class="progress-copy">
        <span>{progress ? "正在安装并校验" : "请在文件选择器中选择音频包"}</span>
        {#if progress}
          <strong>{progress.percent}%</strong>
        {/if}
      </div>
      <div class="progress-track">
        <div style={`width: ${progress?.percent ?? 0}%`}></div>
      </div>
    </div>
  {/if}

  {#if confirmingRemove}
    <div class="remove-confirm" role="alert">
      <span>只删除应用内副本；你下载的原文件会保留。</span>
      <div>
        <button class="text-button" type="button" onclick={onCancelRemove}>取消</button>
        <button class="danger-button" type="button" onclick={onConfirmRemove}>
          确认删除
        </button>
      </div>
    </div>
  {:else}
    <div class="pack-actions">
      <button
        class="primary-button"
        type="button"
        disabled={busyPack !== null}
        onclick={onInstall}
      >
        {installed ? "重新选择并安装" : "选择文件安装"}
      </button>
      {#if installed}
        <button
          class="secondary-button"
          type="button"
          disabled={busyPack !== null}
          onclick={onRequestRemove}
        >
          {isRemoving ? "删除中…" : "删除音频包"}
        </button>
      {/if}
    </div>
  {/if}
</article>

<style>
  .pack-card {
    padding: 15px;
    border: 1px solid #d4e0e7;
    border-radius: 12px;
    background: #fbfdfe;
  }

  .pack-heading,
  .pack-actions,
  .remove-confirm,
  .progress-copy {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .pack-heading {
    align-items: flex-start;
  }

  .pack-heading h3 {
    margin: 0 0 3px;
    color: #243b49;
    font-size: 0.99rem;
  }

  .pack-heading p {
    margin: 0;
    color: #657b88;
    font-size: 0.8rem;
  }

  .pack-state {
    padding: 4px 8px;
    border: 1px solid #d3dde3;
    border-radius: 999px;
    color: #718591;
    font-size: 0.7rem;
    white-space: nowrap;
  }

  .pack-state.installed {
    border-color: #b6d7c5;
    background: #eef8f2;
    color: #2d7450;
  }

  .pack-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 12px;
    margin: 11px 0 12px;
    color: #748894;
    font-size: 0.75rem;
  }

  .pack-meta span:first-child {
    color: #405b6b;
    font-weight: 700;
  }

  .pack-actions {
    justify-content: flex-start;
  }

  button:disabled {
    cursor: not-allowed;
    opacity: 0.55;
  }

  .primary-button,
  .secondary-button,
  .danger-button,
  .text-button {
    padding: 8px 12px;
    border-radius: 8px;
    font-size: 0.8rem;
    cursor: pointer;
  }

  .primary-button {
    border: 1px solid #256d88;
    background: #2b7b98;
    color: #fff;
  }

  .secondary-button {
    border: 1px solid #c9d5dc;
    background: #fff;
    color: #435d6c;
  }

  .danger-button {
    border: 1px solid #c95757;
    background: #bd4646;
    color: #fff;
  }

  .text-button {
    border: 0;
    background: transparent;
    color: #526a78;
  }

  .install-progress {
    margin: 0 0 12px;
    padding: 10px 11px;
    border-radius: 9px;
    background: #eef5f8;
  }

  .progress-copy {
    color: #3c5867;
    font-size: 0.78rem;
  }

  .progress-copy strong {
    color: #256b86;
    font-variant-numeric: tabular-nums;
  }

  .progress-track {
    height: 6px;
    overflow: hidden;
    margin-top: 8px;
    border-radius: 999px;
    background: #d7e3e9;
  }

  .progress-track div {
    height: 100%;
    border-radius: inherit;
    background: #2b7b98;
    transition: width 0.14s ease-out;
  }

  .remove-confirm {
    flex-wrap: wrap;
    padding: 10px 11px;
    border: 1px solid #e3c7c7;
    border-radius: 9px;
    background: #fff6f6;
    color: #744747;
    font-size: 0.78rem;
  }

  .remove-confirm div {
    display: flex;
    gap: 4px;
    margin-left: auto;
  }

  @media (max-width: 760px) {
    .pack-heading {
      gap: 8px;
    }
  }
</style>
