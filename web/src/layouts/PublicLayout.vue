<script setup lang="ts">
import { RouterLink, RouterView } from 'vue-router'
</script>

<template>
  <div class="site-shell">
    <div class="site-atmosphere" aria-hidden="true">
      <div class="site-atmosphere__grid"></div>
      <div class="site-atmosphere__orb site-atmosphere__orb--cyan"></div>
      <div class="site-atmosphere__orb site-atmosphere__orb--blue"></div>
    </div>

    <header class="site-header">
      <div class="container site-header__inner">
        <RouterLink to="/" class="brand" aria-label="AppHub 首页">
          <span class="brand__mark" aria-hidden="true">
            <svg viewBox="0 0 32 32" fill="none">
              <path
                d="M16 2.8 27.4 9.4v13.2L16 29.2 4.6 22.6V9.4L16 2.8Z"
                stroke="currentColor"
                stroke-width="1.6"
              />
              <path
                d="M16 9.2 21.8 12.6v6.8L16 22.8l-5.8-3.4v-6.8L16 9.2Z"
                fill="currentColor"
                fill-opacity=".22"
                stroke="currentColor"
                stroke-width="1.4"
              />
              <circle cx="16" cy="16" r="2" fill="currentColor" />
            </svg>
          </span>
          <span class="brand__text">AppHub<span class="brand__dot">.</span></span>
        </RouterLink>

        <nav class="site-nav" aria-label="主导航">
          <RouterLink to="/products" class="site-nav__link">产品列表</RouterLink>
          <RouterLink
            to="/tutorials"
            class="site-nav__link"
            :class="{ 'router-link-active': $route.path.startsWith('/tutorials') }"
          >
            教程
          </RouterLink>
          <RouterLink to="/admin" class="site-nav__admin">
            管理后台
            <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
              <path
                d="M3 8h9M8.5 4.5 12 8l-3.5 3.5"
                stroke="currentColor"
                stroke-width="1.4"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </RouterLink>
        </nav>
      </div>
    </header>

    <main class="site-main">
      <RouterView />
    </main>

    <footer class="site-footer">
      <div class="container site-footer__inner">
        <div class="site-footer__brand">
          <span class="site-footer__dot" aria-hidden="true"></span>
          <span>AppHub — 软件资产与版本分发平台</span>
        </div>
        <div class="site-footer__links">
          <RouterLink to="/tutorials">接入教程</RouterLink>
          <span class="eyebrow">Firmware · Image · APP · PC · CLI</span>
        </div>
      </div>
    </footer>
  </div>
</template>
