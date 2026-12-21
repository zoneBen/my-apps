<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import {
  ElButton,
  ElForm,
  ElFormItem,
  ElInput,
  ElInputNumber,
  ElMessage,
  ElTag,
} from 'element-plus'
import {
  changePassword,
  disableMfa,
  enableMfa,
  getMfaStatus,
  getSettings,
  setupMfa,
  updateSettings,
  type MfaSetupData,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'

const loading = ref(false)
const saving = ref(false)
const errorText = ref('')

const passwordForm = reactive({
  current: '',
  next: '',
  confirm: '',
})
const passwordSaving = ref(false)

const mfaEnabled = ref(false)
const mfaBusy = ref(false)
const mfaSetup = ref<MfaSetupData | null>(null)
const mfaCode = ref('')
const mfaDisablePassword = ref('')

const form = reactive({
  siteName: 'AppHub',
  likeWeight: 5,
  viewWeight: 1,
  downloadWeight: 3,
  gravity: 1.5,
  recomputeInterval: 300,
})

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    const values = await getSettings()
    form.siteName = String(values['site.name'] ?? 'AppHub')
    form.likeWeight = Number(values['hot.like_weight'] ?? 5)
    form.viewWeight = Number(values['hot.view_weight'] ?? 1)
    form.downloadWeight = Number(values['hot.download_weight'] ?? 3)
    form.gravity = Number(values['hot.gravity'] ?? 1.5)
    form.recomputeInterval = Number(values['hot.recompute_interval_sec'] ?? 300)
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

async function save(): Promise<void> {
  if (!form.siteName.trim()) {
    ElMessage.warning('站点名称不能为空')
    return
  }
  saving.value = true
  errorText.value = ''
  try {
    const values = await updateSettings({
      'site.name': form.siteName.trim(),
      'hot.like_weight': form.likeWeight,
      'hot.view_weight': form.viewWeight,
      'hot.download_weight': form.downloadWeight,
      'hot.gravity': form.gravity,
      'hot.recompute_interval_sec': form.recomputeInterval,
    })
    form.siteName = String(values['site.name'] ?? form.siteName)
    ElMessage.success('设置已保存')
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
    ElMessage.error(errorText.value)
  } finally {
    saving.value = false
  }
}

async function submitPassword(): Promise<void> {
  if (!passwordForm.current || !passwordForm.next) {
    ElMessage.warning('请输入当前密码与新密码')
    return
  }
  if (passwordForm.next.length < 12) {
    ElMessage.warning('新密码长度至少为 12 个字符')
    return
  }
  if (!/[A-Za-z]/.test(passwordForm.next) || !/\d/.test(passwordForm.next)) {
    ElMessage.warning('新密码需同时包含字母和数字')
    return
  }
  if (passwordForm.next !== passwordForm.confirm) {
    ElMessage.warning('两次输入的新密码不一致')
    return
  }
  passwordSaving.value = true
  try {
    await changePassword(passwordForm.current, passwordForm.next)
    passwordForm.current = ''
    passwordForm.next = ''
    passwordForm.confirm = ''
    ElMessage.success('密码已修改，其他会话已失效')
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    passwordSaving.value = false
  }
}

async function loadMfaStatus(): Promise<void> {
  try {
    const status = await getMfaStatus()
    mfaEnabled.value = status.enabled
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}

async function startMfaSetup(): Promise<void> {
  mfaBusy.value = true
  try {
    mfaSetup.value = await setupMfa()
    mfaCode.value = ''
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    mfaBusy.value = false
  }
}

async function confirmMfa(): Promise<void> {
  if (!/^\d{6}$/.test(mfaCode.value.trim())) {
    ElMessage.warning('请输入 6 位动态验证码')
    return
  }
  mfaBusy.value = true
  try {
    const status = await enableMfa(mfaCode.value.trim())
    mfaEnabled.value = status.enabled
    mfaSetup.value = null
    mfaCode.value = ''
    ElMessage.success('MFA 已启用')
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    mfaBusy.value = false
  }
}

async function handleDisableMfa(): Promise<void> {
  if (!mfaDisablePassword.value) {
    ElMessage.warning('请输入当前密码')
    return
  }
  mfaBusy.value = true
  try {
    const status = await disableMfa(mfaDisablePassword.value)
    mfaEnabled.value = status.enabled
    mfaDisablePassword.value = ''
    ElMessage.success('MFA 已关闭')
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    mfaBusy.value = false
  }
}

onMounted(() => {
  void load()
  void loadMfaStatus()
})
</script>

<template>
  <div v-loading="loading" class="settings-page">
    <section class="panel-card">
      <h2>站点设置</h2>
      <p class="muted" style="font-size: 13px; margin: 0 0 16px">
        影响公开站点展示与后续“最火作品”热度计算。运行参数（端口、数据库等）请在配置文件中修改。
      </p>
      <div v-if="errorText" class="error-text" style="margin-bottom: 12px">{{ errorText }}</div>

      <ElForm label-position="top">
        <div class="form-grid">
          <ElFormItem label="站点名称">
            <ElInput v-model="form.siteName" maxlength="100" />
          </ElFormItem>
          <ElFormItem label="热度重算周期（秒）">
            <ElInputNumber v-model="form.recomputeInterval" :min="30" :step="30" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="点赞权重">
            <ElInputNumber v-model="form.likeWeight" :min="0" :step="0.5" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="浏览权重">
            <ElInputNumber v-model="form.viewWeight" :min="0" :step="0.5" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="下载权重">
            <ElInputNumber v-model="form.downloadWeight" :min="0" :step="0.5" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="时间衰减指数">
            <ElInputNumber v-model="form.gravity" :min="0.1" :step="0.1" style="width: 100%" />
          </ElFormItem>
        </div>
      </ElForm>
      <ElButton type="primary" :loading="saving" @click="save">保存设置</ElButton>
    </section>

    <section class="panel-card">
      <h2>账号安全</h2>
      <p class="muted" style="font-size: 13px; margin: 0 0 16px">
        修改管理员登录密码（修改后其他会话立即失效）并管理多因素认证。
      </p>

      <h3 class="section-title">修改密码</h3>
      <ElForm label-position="top">
        <div class="form-grid">
          <ElFormItem label="当前密码">
            <ElInput
              v-model="passwordForm.current"
              type="password"
              show-password
              autocomplete="current-password"
            />
          </ElFormItem>
          <ElFormItem label="新密码（至少 12 位，含字母与数字）">
            <ElInput
              v-model="passwordForm.next"
              type="password"
              show-password
              autocomplete="new-password"
            />
          </ElFormItem>
          <ElFormItem label="确认新密码">
            <ElInput
              v-model="passwordForm.confirm"
              type="password"
              show-password
              autocomplete="new-password"
            />
          </ElFormItem>
        </div>
      </ElForm>
      <ElButton type="primary" :loading="passwordSaving" @click="submitPassword">
        修改密码
      </ElButton>

      <div class="security-divider"></div>

      <h3 class="section-title">
        多因素认证（MFA / TOTP）
        <ElTag :type="mfaEnabled ? 'success' : 'info'" size="small" style="margin-left: 8px">
          {{ mfaEnabled ? '已启用' : '未启用' }}
        </ElTag>
      </h3>

      <template v-if="mfaEnabled">
        <p class="muted security-desc">
          登录后台时需要输入验证器生成的 6 位动态验证码。关闭 MFA 需验证当前密码。
        </p>
        <div class="mfa-row">
          <ElInput
            v-model="mfaDisablePassword"
            type="password"
            show-password
            placeholder="当前密码"
            style="max-width: 260px"
          />
          <ElButton type="danger" :loading="mfaBusy" @click="handleDisableMfa">关闭 MFA</ElButton>
        </div>
      </template>

      <template v-else-if="mfaSetup">
        <p class="muted security-desc">
          使用支持 TOTP 的验证器（如 Google Authenticator / Microsoft Authenticator）添加以下密钥，
          或导入下方的 otpauth URI，然后输入 6 位验证码完成启用。
        </p>
        <ElInput :model-value="mfaSetup.secret" readonly class="mfa-secret" />
        <ElInput :model-value="mfaSetup.otpauth_uri" readonly style="margin-top: 8px" />
        <div class="mfa-row" style="margin-top: 12px">
          <ElInput
            v-model="mfaCode"
            maxlength="6"
            inputmode="numeric"
            placeholder="6 位动态验证码"
            style="max-width: 200px"
          />
          <ElButton type="primary" :loading="mfaBusy" @click="confirmMfa">确认启用</ElButton>
          <ElButton @click="mfaSetup = null">取消</ElButton>
        </div>
      </template>

      <template v-else>
        <p class="muted security-desc">启用后登录需同时提供密码与 6 位动态验证码，提升账号安全性。</p>
        <ElButton type="primary" :loading="mfaBusy" @click="startMfaSetup">开始启用 MFA</ElButton>
      </template>
    </section>
  </div>
</template>

<style scoped>
.settings-page {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.panel-card {
  background: linear-gradient(158deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: var(--radius-md);
  padding: var(--space-5);
  max-width: 760px;
  backdrop-filter: blur(16px);
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.3);
}

.panel-card h2 {
  margin: 0 0 6px;
  font-family: var(--font-display);
  font-size: 20px;
}

.section-title {
  margin: 0 0 12px;
  font-size: 15px;
  font-weight: 600;
  color: #e4f1ff;
}

.security-divider {
  border-top: 1px solid rgba(96, 165, 250, 0.14);
  margin: 22px 0;
}

.security-desc {
  margin: 0 0 12px;
  font-size: 13px;
  line-height: 1.7;
}

.mfa-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.mfa-secret :deep(.el-input__inner) {
  font-family: var(--font-mono);
  letter-spacing: 0.08em;
  color: #9ff3fc;
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 16px;
}

@media (max-width: 640px) {
  .form-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
