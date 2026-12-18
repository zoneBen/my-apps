<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'

const route = useRoute()
const title = computed(() => String(route.meta.title ?? '功能模块'))
</script>

<template>
  <div class="admin-page">
    <h2>{{ title }}</h2>
    <p>
      该模块的界面与接口将在后续里程碑按设计文档实现。当前为 M0 项目骨架，
      用于验证路由、布局、鉴权守卫与构建部署链路。
    </p>
  </div>
</template>
