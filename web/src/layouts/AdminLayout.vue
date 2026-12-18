<script setup lang="ts">
import { computed } from 'vue'
import { RouterView, useRoute, useRouter } from 'vue-router'
import {
  ElAside,
  ElButton,
  ElContainer,
  ElHeader,
  ElMain,
  ElMenu,
  ElMenuItem,
  ElMessage,
} from 'element-plus'
import 'element-plus/dist/index.css'
import { useAuthStore } from '../stores/auth'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const pageTitle = computed(() => String(route.meta.title ?? '管理后台'))
const username = computed(() => auth.admin?.username ?? 'admin')

async function handleLogout(): Promise<void> {
  await auth.logout()
  ElMessage.success('已退出登录')
  await router.push({ name: 'admin-login' })
}
</script>

<template>
  <el-container class="admin-shell">
    <el-aside width="220px" class="admin-aside">
      <div class="admin-aside__brand">
        <span class="brand__mark" aria-hidden="true"></span>
        AppHub
      </div>
      <el-menu router :default-active="route.path" class="admin-menu">
        <el-menu-item index="/admin/dashboard">数据概览</el-menu-item>
        <el-menu-item index="/admin/products">产品管理</el-menu-item>
        <el-menu-item index="/admin/ads">开屏广告</el-menu-item>
        <el-menu-item index="/admin/notices">安全通知</el-menu-item>
        <el-menu-item index="/admin/api-keys">API 密钥</el-menu-item>
        <el-menu-item index="/admin/audit">审计日志</el-menu-item>
        <el-menu-item index="/admin/settings">系统设置</el-menu-item>
      </el-menu>
    </el-aside>

    <el-container>
      <el-header class="admin-header">
        <span class="admin-header__title">{{ pageTitle }}</span>
        <div class="admin-header__user">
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
