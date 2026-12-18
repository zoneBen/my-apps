<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink, useRoute } from 'vue-router'

const route = useRoute()
const slug = computed(() => String(route.params.slug ?? ''))
</script>

<template>
  <div class="container detail-shell">
    <article class="detail-card">
      <div class="eyebrow">Product Detail · {{ slug }}</div>
      <h1>产品详情页</h1>
      <p class="muted">
        骨架路由已就绪。产品元数据、主视频/图库、Markdown 详情、点赞与版本下载将在里程碑 M2 接入。
      </p>
      <div class="hero__actions" style="margin-top: 24px">
        <RouterLink :to="{ name: 'products' }" class="btn btn--primary">返回产品列表</RouterLink>
        <RouterLink to="/" class="btn">回到首页</RouterLink>
      </div>
    </article>
  </div>
</template>
