<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { RouterView, useRoute, useRouter } from 'vue-router'
import {
  ElAside,
  ElButton,
  ElContainer,
  ElHeader,
  ElIcon,
  ElMain,
  ElMenu,
  ElMenuItem,
  ElMessage,
} from 'element-plus'
import {
  Bell,
  Box,
  CollectionTag,
  DataBoard,
  Document,
  Key,
  Picture,
  Setting,
} from '@element-plus/icons-vue'
import 'element-plus/dist/index.css'
import 'element-plus/theme-chalk/dark/css-vars.css'
import '../styles/element-theme.css'
import { useAuthStore } from '../stores/auth'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const pageTitle = computed(() => String(route.meta.title ?? '管理后台'))
const username = computed(() => auth.admin?.username ?? 'admin')
const menuOpen = ref(false)

watch(
  () => route.fullPath,
  () => {
    menuOpen.value = false
  },
)

async function handleLogout(): Promise<void> {
  await auth.logout()
  ElMessage.success('已退出登录')
  await router.push({ name: 'admin-login' })
}
</script>

<template>
  <el-container class="admin-shell">
    <div v-if="menuOpen" class="admin-overlay" aria-hidden="true" @click="menuOpen = false"></div>
    <el-aside
      width="232px"
      class="admin-aside"
      :class="{ 'admin-aside--open': menuOpen }"
    >
      <div class="admin-aside__brand">
        <span class="brand__mark" aria-hidden="true">
          <svg viewBox="0 0 32 32" fill="none">
            <path
              d="M16 2.8 27.4 9.4v13.2L16 29.2 4.6 22.6V9.4L16 2.8Z"
              stroke="currentColor"
              stroke-width="1.6"
            />
            <circle cx="16" cy="16" r="4" fill="currentColor" fill-opacity=".35" stroke="currentColor" stroke-width="1.4" />
          </svg>
        </span>
        <span class="brand__text">AppHub<span class="brand__dot">.</span></span>
        <span class="admin-aside__tag">ADMIN</span>
      </div>
      <el-menu
        router
        :default-active="route.path"
        class="admin-menu"
        @select="menuOpen = false"
      >
        <el-menu-item index="/admin/dashboard" title="数据概览">
          <ElIcon><DataBoard /></ElIcon>
          <span>数据概览</span>
        </el-menu-item>
        <el-menu-item index="/admin/products" title="产品管理">
          <ElIcon><Box /></ElIcon>
          <span>产品管理</span>
        </el-menu-item>
        <el-menu-item index="/admin/categories" title="产品分类">
          <ElIcon><CollectionTag /></ElIcon>
          <span>产品分类</span>
        </el-menu-item>
        <el-menu-item index="/admin/ads" title="开屏广告">
          <ElIcon><Picture /></ElIcon>
          <span>开屏广告</span>
        </el-menu-item>
        <el-menu-item index="/admin/notices" title="安全通知">
          <ElIcon><Bell /></ElIcon>
          <span>安全通知</span>
        </el-menu-item>
        <el-menu-item index="/admin/api-keys" title="API 密钥">
          <ElIcon><Key /></ElIcon>
          <span>API 密钥</span>
        </el-menu-item>
        <el-menu-item index="/admin/audit" title="审计日志">
          <ElIcon><Document /></ElIcon>
          <span>审计日志</span>
        </el-menu-item>
        <el-menu-item index="/admin/settings" title="系统设置">
          <ElIcon><Setting /></ElIcon>
          <span>系统设置</span>
        </el-menu-item>
      </el-menu>
      <div class="admin-aside__foot">
        <span class="admin-aside__pulse"></span>
        <span>SYSTEM ONLINE</span>
      </div>
    </el-aside>

    <el-container class="admin-workspace">
      <el-header class="admin-header">
        <div class="admin-header__left">
          <button
            type="button"
            class="admin-menu-toggle"
            aria-label="打开导航菜单"
            @click="menuOpen = !menuOpen"
          >
            ☰
          </button>
          <span class="admin-header__title">{{ pageTitle }}</span>
        </div>
        <div class="admin-header__user">
          <span class="admin-header__avatar" aria-hidden="true">{{ username.slice(0, 1).toUpperCase() }}</span>
          <span>{{ username }}</span>
          <el-button size="small" @click="handleLogout">退出登录</el-button>
        </div>
      </el-header>
      <el-main class="admin-main">
        <RouterView />
      </el-main>
    </el-container>
  </el-container>
</template>
