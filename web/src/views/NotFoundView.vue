<script setup lang="ts">
import { RouterLink } from 'vue-router'
</script>

<template>
  <div class="container detail-shell">
    <div class="detail-card">
      <div class="eyebrow">404</div>
      <h1>页面不存在</h1>
      <p class="muted">你访问的地址不存在或已被移动。</p>
      <div class="hero__actions" style="margin-top: 24px">
        <RouterLink to="/" class="btn btn--primary">回到首页</RouterLink>
        <RouterLink to="/products" class="btn">浏览产品</RouterLink>
      </div>
    </div>
  </div>
</template>
