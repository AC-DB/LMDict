<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";

  import { packOption } from "../lib/audioPacks";
  import DictionaryViewer from "../lib/components/DictionaryViewer.svelte";
  import SearchPanel from "../lib/components/SearchPanel.svelte";
  import SettingsDialog from "../lib/components/SettingsDialog.svelte";
  import type {
    AudioInstallProgress,
    AudioInstallResult,
    AudioPackType,
    AudioRemoveResult,
    BusyKind,
    PackStatus,
    SearchResult,
  } from "../lib/types";

  let iframeSrc = $state("");
  let selectedWord = $state("");
  let toastMessage = $state("");
  let status = $state<PackStatus | null>(null);
  let settingsOpen = $state(false);
  let busyPack = $state<AudioPackType | null>(null);
  let busyKind = $state<BusyKind>(null);
  let audioProgress = $state<AudioInstallProgress | null>(null);
  let pendingRemove = $state<AudioPackType | null>(null);

  let unlistenProgress: UnlistenFn | undefined;
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  function showToast(message: string) {
    toastMessage = message;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastMessage = "";
    }, 4500);
  }

  function handleSelect(result: SearchResult) {
    selectedWord = result.headword;
    iframeSrc = "https://dict.localhost/entry/" + result.entry_id;
  }

  async function refreshPackStatus() {
    try {
      status = await invoke<PackStatus>("ld6_pack_status");
    } catch (reason) {
      showToast("基础包状态读取失败：" + String(reason));
    }
  }

  function openSettings() {
    pendingRemove = null;
    settingsOpen = true;
  }

  function closeSettings() {
    if (busyPack) return;
    settingsOpen = false;
    pendingRemove = null;
  }

  async function installPack(packType: AudioPackType) {
    if (busyPack) return;
    busyPack = packType;
    busyKind = "install";
    audioProgress = null;
    pendingRemove = null;
    try {
      const result = await invoke<AudioInstallResult>("ld6_install_audio_pack", {
        packType,
      });
      if (!result.cancelled && result.installed) {
        showToast(packOption(packType).title + "安装完成。");
        await refreshPackStatus();
      }
    } catch (reason) {
      showToast("安装失败：" + String(reason));
    } finally {
      busyPack = null;
      busyKind = null;
      audioProgress = null;
    }
  }

  async function removePack(packType: AudioPackType) {
    if (busyPack) return;
    pendingRemove = null;
    busyPack = packType;
    busyKind = "remove";
    try {
      const result = await invoke<AudioRemoveResult>("ld6_remove_audio_pack", {
        packType,
      });
      if (result.removed) {
        showToast(packOption(packType).title + "已从本应用删除。");
        await refreshPackStatus();
      }
    } catch (reason) {
      showToast("删除失败：" + String(reason));
    } finally {
      busyPack = null;
      busyKind = null;
    }
  }

  $effect(() => {
    let disposed = false;
    void refreshPackStatus();
    void listen<AudioInstallProgress>("ld6-audio-progress", (event) => {
      if (busyKind !== "install" || busyPack !== event.payload.pack_type) return;
      audioProgress = event.payload;
    }).then((unlisten) => {
      if (disposed) {
        unlisten();
      } else {
        unlistenProgress = unlisten;
      }
    });

    return () => {
      disposed = true;
      unlistenProgress?.();
      if (toastTimer) clearTimeout(toastTimer);
    };
  });
</script>

<svelte:head>
  <title>LMDict · 朗文当代 6</title>
</svelte:head>

<main>
  <SearchPanel
    {status}
    hasSelection={Boolean(iframeSrc)}
    onSelect={handleSelect}
    onSettings={openSettings}
    onToast={showToast}
  />
  <DictionaryViewer {iframeSrc} {selectedWord} onAudioError={showToast} />
</main>

<SettingsDialog
  open={settingsOpen}
  {status}
  {busyPack}
  {busyKind}
  progress={audioProgress}
  {pendingRemove}
  onClose={closeSettings}
  onInstall={(packType: AudioPackType) => void installPack(packType)}
  onRequestRemove={(packType: AudioPackType) => {
    pendingRemove = packType;
  }}
  onConfirmRemove={(packType: AudioPackType) => void removePack(packType)}
  onCancelRemove={() => {
    pendingRemove = null;
  }}
/>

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

  :global(button),
  :global(input) {
    font: inherit;
  }

  main {
    height: 100vh;
    height: 100dvh;
    display: grid;
    grid-template-columns: minmax(270px, 330px) minmax(0, 1fr);
    gap: 12px;
    padding:
      max(12px, env(safe-area-inset-top, 0px))
      max(12px, env(safe-area-inset-right, 0px))
      max(12px, env(safe-area-inset-bottom, 0px))
      max(12px, env(safe-area-inset-left, 0px));
    box-sizing: border-box;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: calc(24px + env(safe-area-inset-bottom, 0px));
    z-index: 40;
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

  @media (max-width: 760px) {
    :global(body) {
      overflow: auto;
    }

    main {
      height: 100dvh;
      min-height: 0;
      grid-template-columns: 1fr;
      grid-template-rows: minmax(190px, 42vh) minmax(0, 1fr);
      gap: 8px;
      padding:
        max(8px, env(safe-area-inset-top, 0px))
        max(8px, env(safe-area-inset-right, 0px))
        max(8px, env(safe-area-inset-bottom, 0px))
        max(8px, env(safe-area-inset-left, 0px));
    }
  }
</style>
