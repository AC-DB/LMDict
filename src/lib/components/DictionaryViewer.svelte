<script lang="ts">
  let {
    iframeSrc,
    selectedWord,
    onAudioError,
  }: {
    iframeSrc: string;
    selectedWord: string;
    onAudioError: (message: string) => void;
  } = $props();

  function handleMessage(event: MessageEvent) {
    if (event.origin !== "https://dict.localhost") return;
    const data = event.data as { type?: string; url?: string } | null;
    if (data?.type !== "dict-audio-error") return;
    const packName = data.url?.includes("/audio/exa/")
      ? "例句音频包"
      : "单词发音包";
    onAudioError("未安装或无法读取" + packName + "，请安装对应音频资源后重试。");
  }

  $effect(() => {
    window.addEventListener("message", handleMessage);
    return () => window.removeEventListener("message", handleMessage);
  });
</script>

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

<style>
  .viewer {
    min-height: 0;
    overflow: hidden;
    display: grid;
    border: 1px solid #cfdae2;
    border-radius: 14px;
    background: #fff;
    box-shadow: 0 10px 28px rgb(23 34 44 / 7%);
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

  @media (max-width: 760px) {
    .viewer-placeholder {
      padding: 20px;
    }
  }
</style>
