<script setup lang="ts">
import { reactive, ref } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import { ElAlert, ElButton, ElForm, ElFormItem, ElInput, ElMessage } from 'element-plus'
import 'element-plus/dist/index.css'
import 'element-plus/theme-chalk/dark/css-vars.css'
import '../../styles/element-theme.css'
import { useAuthStore } from '../../stores/auth'
import { ApiError, getErrorMessage } from '../../api/http'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const form = reactive({
  username: '',
  password: '',
  totpCode: '',
})
const submitting = ref(false)
const mfaRequired = ref(false)
const errorText = ref('')

async function submit(): Promise<void> {
  if (!form.username.trim() || !form.password) {
    errorText.value = '请输入用户名和密码'
    return
  }
  if (mfaRequired.value && !form.totpCode.trim()) {
    errorText.value = '请输入动态验证码'
    return
  }
  submitting.value = true
  errorText.value = ''
  try {
    await auth.login(form.username.trim(), form.password, form.totpCode.trim() || undefined)
    ElMessage.success('登录成功')
    const redirect =
      typeof route.query.redirect === 'string' && route.query.redirect.startsWith('/')
        ? route.query.redirect
        : '/admin/dashboard'
    await router.replace(redirect)
  } catch (error: unknown) {
    if (
      error instanceof ApiError &&
      (error.code === 'MFA_REQUIRED' || error.code === 'MFA_INVALID')
    ) {
      mfaRequired.value = true
    }
    errorText.value = getErrorMessage(error)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div class="admin-login">
    <div class="admin-login__glow" aria-hidden="true"></div>
    <RouterLink to="/" class="admin-login__back">← 返回公开站</RouterLink>
    <el-form class="admin-login__card" label-position="top">
      <div class="admin-login__brand">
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
        <span>AppHub<span class="brand__dot">.</span></span>
      </div>
      <div class="eyebrow">Admin Console · Secure Access</div>
      <h1>登录管理后台</h1>

      <el-form-item label="用户名">
        <el-input v-model="form.username" autocomplete="username" placeholder="admin" />
      </el-form-item>
      <el-form-item label="密码">
        <el-input
          v-model="form.password"
          type="password"
          show-password
          autocomplete="current-password"
          placeholder="请输入密码"
          @keyup.enter="submit"
        />
      </el-form-item>

      <el-form-item v-if="mfaRequired" label="动态验证码">
        <el-input
          v-model="form.totpCode"
          maxlength="6"
          inputmode="numeric"
          autocomplete="one-time-code"
          placeholder="请输入 6 位动态验证码"
          @keyup.enter="submit"
        />
      </el-form-item>

      <el-alert
        v-if="errorText"
        :title="errorText"
        type="error"
        :closable="false"
        show-icon
        style="margin-bottom: 16px"
      />

      <el-button
        type="primary"
        native-type="button"
        :loading="submitting"
        style="width: 100%"
        @click="submit"
      >
        登录
      </el-button>

      <p class="admin-login__hint">
        连续登录失败将触发临时锁定并记录审计日志；建议启用 MFA 动态验证码。
      </p>
    </el-form>
  </div>
</template>
