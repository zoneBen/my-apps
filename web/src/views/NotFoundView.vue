<script setup lang="ts">
import { RouterLink } from 'vue-router'
</script>

<template>
  <div class="container detail-shell">
    <div class="not-found glass-panel">
      <div class="not-found__code" aria-hidden="true">404</div>
      <div class="eyebrow">Signal Lost · Page Not Found</div>
      <h1>页面不存在</h1>
      <p class="muted">你访问的地址不存在或已被移动，可以回到首页继续浏览已发布的软件资产。</p>
      <div class="not-found__actions">
        <RouterLink to="/" class="btn btn--primary btn--lg">回到首页</RouterLink>
        <RouterLink to="/products" class="btn btn--lg">浏览产品</RouterLink>
      </div>
    </div>
  </div>
</template>

<style scoped>
.not-found {
  position: relative;
  overflow: hidden;
  max-width: 720px;
  margin: 0 auto;
  padding: clamp(40px, 7vw, 72px);
  text-align: center;
  border-radius: var(--radius-lg);
  border: 1px solid rgba(96, 165, 250, 0.2);
  box-shadow: var(--shadow-card);
}

.not-found::before {
  content: "";
  position: absolute;
  inset: 0;
  background:
    radial-gradient(circle at 50% 0%, rgba(34, 211, 238, 0.18), transparent 58%),
    linear-gradient(rgba(96, 165, 250, 0.08) 1px, transparent 1px),
    linear-gradient(90deg, rgba(96, 165, 250, 0.08) 1px, transparent 1px);
  background-size: auto, 36px 36px, 36px 36px;
  mask-image: radial-gradient(ellipse 90% 80% at 50% 40%, #000 20%, transparent 82%);
  -webkit-mask-image: radial-gradient(ellipse 90% 80% at 50% 40%, #000 20%, transparent 82%);
  pointer-events: none;
}

.not-found__code {
  position: relative;
  font-family: var(--font-mono);
  font-size: clamp(84px, 16vw, 148px);
  font-weight: 700;
  line-height: 1;
  letter-spacing: -0.04em;
  background: linear-gradient(110deg, #a5f3fc, #22d3ee 38%, #3b82f6 72%, #8b5cf6);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
  filter: drop-shadow(0 0 32px rgba(34, 211, 238, 0.34));
  margin-bottom: 12px;
}

.not-found h1 {
  margin: 10px 0 10px;
  font-family: var(--font-display);
  font-size: clamp(26px, 4vw, 36px);
  font-weight: 700;
  letter-spacing: -0.02em;
  color: #f4faff;
}

.not-found p {
  margin: 0 auto;
  max-width: 42ch;
  font-size: 14px;
  line-height: 1.8;
}

.not-found__actions {
  position: relative;
  display: flex;
  justify-content: center;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 28px;
}
</style>
