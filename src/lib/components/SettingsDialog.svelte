<script lang="ts">
  import { AUDIO_PACKS } from "../audioPacks";
  import type {
    AudioInstallProgress,
    AudioPackType,
    BusyKind,
    PackStatus,
  } from "../types";

  import AudioPackCard from "./AudioPackCard.svelte";

  let {
    open,
    status,
    busyPack,
    busyKind,
    progress,
    pendingRemove,
    onClose,
    onInstall,
    onRequestRemove,
    onConfirmRemove,
    onCancelRemove,
  }: {
    open: boolean;
    status: PackStatus | null;
    busyPack: AudioPackType | null;
    busyKind: BusyKind;
    progress: AudioInstallProgress | null;
    pendingRemove: AudioPackType | null;
    onClose: () => void;
    onInstall: (packType: AudioPackType) => void;
    onRequestRemove: (packType: AudioPackType) => void;
    onConfirmRemove: (packType: AudioPackType) => void;
    onCancelRemove: () => void;
  } = $props();

  function handleWindowKeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") {
      event.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if open}
  <div class="settings-layer">
    <button
      class="settings-scrim"
      type="button"
      aria-label="关闭资源设置"
      onclick={onClose}
      disabled={busyPack !== null}
    ></button>
    <div
      class="settings-panel"
      role="dialog"
      aria-modal="true"
      aria-labelledby="settings-title"
    >
      <header class="settings-header">
        <div>
          <p class="eyebrow">可选资源</p>
          <h2 id="settings-title">音频包管理</h2>
        </div>
        <button
          class="close-button"
          type="button"
          aria-label="关闭资源设置"
          onclick={onClose}
          disabled={busyPack !== null}
        >
          ×
        </button>
      </header>

      <p class="settings-note">
        音频包需自行从发布页下载。安装只复制到本应用目录，不会删除你下载的原文件。
      </p>

      <div class="pack-list">
        {#each AUDIO_PACKS as pack (pack.packType)}
          <AudioPackCard
            {pack}
            {status}
            {busyPack}
            {busyKind}
            progress={progress?.pack_type === pack.packType ? progress : null}
            confirmingRemove={pendingRemove === pack.packType}
            onInstall={() => onInstall(pack.packType)}
            onRequestRemove={() => onRequestRemove(pack.packType)}
            onConfirmRemove={() => onConfirmRemove(pack.packType)}
            {onCancelRemove}
          />
        {/each}
      </div>

      {#if status}
        <p class="packs-location" title={status.packs_dir}>
          应用资源目录：{status.packs_dir}
        </p>
      {/if}
    </div>
  </div>
{/if}

<style>
  .settings-layer {
    position: fixed;
    inset: 0;
    z-index: 30;
    display: grid;
    place-items: center;
    padding:
      max(20px, env(safe-area-inset-top, 0px))
      max(20px, env(safe-area-inset-right, 0px))
      max(20px, env(safe-area-inset-bottom, 0px))
      max(20px, env(safe-area-inset-left, 0px));
    box-sizing: border-box;
  }

  .settings-scrim {
    position: absolute;
    inset: 0;
    border: 0;
    background: rgb(18 31 40 / 42%);
    backdrop-filter: blur(2px);
    cursor: pointer;
  }

  .settings-panel {
    position: relative;
    z-index: 1;
    width: min(620px, 100%);
    max-height: min(720px, calc(100vh - 40px));
    max-height: min(720px, calc(100dvh - 40px - env(safe-area-inset-top, 0px) - env(safe-area-inset-bottom, 0px)));
    overflow: auto;
    padding: 22px;
    border: 1px solid #c6d5de;
    border-radius: 16px;
    background: #fff;
    box-shadow: 0 24px 70px rgb(17 32 42 / 30%);
    box-sizing: border-box;
  }

  .settings-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .eyebrow {
    margin: 0 0 2px;
    color: #2c6f8a;
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .settings-header h2 {
    margin: 0;
    color: #203542;
    font-size: 1.35rem;
  }

  .close-button {
    width: 34px;
    height: 34px;
    border: 1px solid #c9d6de;
    border-radius: 9px;
    background: #f8fbfc;
    color: #526875;
    font-size: 1.3rem;
    line-height: 1;
    cursor: pointer;
  }

  .close-button:disabled,
  .settings-scrim:disabled {
    cursor: not-allowed;
    opacity: 0.55;
  }

  .settings-note {
    margin: 14px 0 18px;
    padding: 10px 12px;
    border-radius: 9px;
    background: #f1f7fa;
    color: #486170;
    font-size: 0.82rem;
    line-height: 1.6;
  }

  .pack-list {
    display: grid;
    gap: 12px;
  }

  .packs-location {
    margin: 16px 2px 0;
    overflow: hidden;
    color: #8799a3;
    font-size: 0.68rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (max-width: 760px) {
    .settings-layer {
      align-items: end;
      padding:
        max(8px, env(safe-area-inset-top, 0px))
        max(8px, env(safe-area-inset-right, 0px))
        max(8px, env(safe-area-inset-bottom, 0px))
        max(8px, env(safe-area-inset-left, 0px));
    }

    .settings-panel {
      max-height: calc(100dvh - 16px - env(safe-area-inset-top, 0px) - env(safe-area-inset-bottom, 0px));
      padding: 18px 14px;
      border-radius: 16px 16px 10px 10px;
    }
  }
</style>
