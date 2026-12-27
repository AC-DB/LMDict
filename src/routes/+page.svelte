<script lang="ts">
  const appName = "LMDict";
</script>

<svelte:head>
  <title>{appName} · 朗文当代 6</title>
</svelte:head>

<main>
  <section class="card">
    <p class="eyebrow">离线英汉词典</p>
    <h1>{appName}</h1>
    <p class="status">阶段 0：Tauri + Svelte 基线已就绪</p>
    <p class="hint">下一步将接入 LD6P 基础词典包。</p>
  </section>
</main>

<style>
  :global(:root) {
    font-family:
      Inter, "Segoe UI", "Microsoft YaHei", system-ui, sans-serif;
    color: #18212b;
    background: #f2f5f7;
    font-synthesis: none;
    text-rendering: optimizeLegibility;
  }

  :global(body) {
    margin: 0;
    min-width: 320px;
    min-height: 100vh;
  }

  main {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 24px;
    box-sizing: border-box;
  }

  .card {
    width: min(520px, 100%);
    padding: 40px;
    border: 1px solid #d8e0e6;
    border-radius: 18px;
    background: #ffffff;
    box-shadow: 0 14px 40px rgb(24 33 43 / 8%);
  }

  .eyebrow {
    margin: 0 0 8px;
    color: #2c6f8a;
    font-size: 0.8rem;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  h1 {
    margin: 0;
    font-size: clamp(2.2rem, 7vw, 3.6rem);
    letter-spacing: -0.04em;
  }

  .status {
    margin: 24px 0 8px;
    color: #245a70;
    font-weight: 600;
  }

  .hint {
    margin: 0;
    color: #65727d;
    line-height: 1.7;
  }

  @media (max-width: 520px) {
    .card {
      padding: 28px 24px;
    }
  }
</style>

