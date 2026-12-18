<script setup lang="ts">
import { RouterLink, RouterView } from 'vue-router'
</script>

<template>
  <div class="site-shell">
    <header class="site-header">
      <div class="container site-header__inner">
        <RouterLink to="/" class="brand" aria-label="AppHub 首页">
          <span class="brand__mark" aria-hidden="true"></span>
          AppHub
        </RouterLink>
        <nav class="site-nav" aria-label="主导航">
          <RouterLink to="/products">产品列表</RouterLink>
          <RouterLink to="/admin" class="site-nav__admin">管理后台</RouterLink>
        </nav>
      </div>
    </header>

    <main class="site-main">
      <RouterView />
    </main>

    <footer class="site-footer">
      <div class="container site-footer__inner">
        <span>AppHub — 软件资产与版本分发平台</span>
        <span class="eyebrow">Firmware · Image · APP · PC · CLI</span>
      </div>
    </footer>
  </div>
</template>
