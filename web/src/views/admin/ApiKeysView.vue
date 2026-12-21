<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import {
  ElButton,
  ElCheckbox,
  ElCheckboxGroup,
  ElDialog,
  ElForm,
  ElFormItem,
  ElInput,
  ElMessage,
  ElMessageBox,
  ElOption,
  ElRadio,
  ElRadioGroup,
  ElSelect,
  ElTable,
  ElTableColumn,
  ElTag,
} from 'element-plus'
import {
  createApiKey,
  listApiKeys,
  revokeApiKey,
  type ApiKeyItem,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { formatDateTime } from '../../utils/format'

const allScopes = [
  { value: 'products:read', label: 'products:read · 读取产品（含草稿）' },
  { value: 'products:write', label: 'products:write · 创建/更新产品草稿' },
  { value: 'products:publish', label: 'products:publish · 产品上架（草稿 / 已归档恢复发布）' },
  { value: 'channels:write', label: 'channels:write · 管理升级通道' },
  { value: 'uploads:write', label: 'uploads:write · 上传文件与制品' },
  { value: 'releases:read', label: 'releases:read · 读取发布与制品' },
  { value: 'releases:write', label: 'releases:write · 创建/更新发布草稿' },
  { value: 'releases:publish', label: 'releases:publish · 发布 / 撤回版本' },
  { value: 'ads:write', label: 'ads:write · 管理开屏广告（预留）' },
  { value: 'notices:write', label: 'notices:write · 管理安全通知（预留）' },
  { value: 'metrics:read', label: 'metrics:read · 读取指标概览' },
]

const presets: Record<string, string[]> = {
  draft: [
    'products:read',
    'products:write',
    'channels:write',
    'uploads:write',
    'releases:read',
    'releases:write',
  ],
  publish: [
    'products:read',
    'products:write',
    'products:publish',
    'channels:write',
    'uploads:write',
    'releases:read',
    'releases:write',
    'releases:publish',
  ],
  readonly: ['products:read', 'releases:read', 'metrics:read'],
}

const keys = ref<ApiKeyItem[]>([])
const loading = ref(false)
const saving = ref(false)
const errorText = ref('')
const createVisible = ref(false)
const tokenVisible = ref(false)
const createdToken = ref('')

const form = reactive({
  name: '',
  preset: 'draft' as 'draft' | 'publish' | 'readonly' | 'custom',
  scopes: [...presets.draft] as string[],
  expiryDays: 90,
})

function keyStatus(key: ApiKeyItem): 'active' | 'revoked' | 'expired' {
  if (key.revoked_at !== null) return 'revoked'
  if (key.expires_at !== null && key.expires_at <= Date.now()) return 'expired'
  return 'active'
}

const statusLabels: Record<string, string> = {
  active: '有效',
  revoked: '已吊销',
  expired: '已过期',
}
const statusTypes: Record<string, 'success' | 'info' | 'warning'> = {
  active: 'success',
  revoked: 'info',
  expired: 'warning',
}

const activeKeyCount = computed(() => keys.value.filter((key) => keyStatus(key) === 'active').length)

watch(
  () => form.preset,
  (preset) => {
    if (preset !== 'custom') {
      form.scopes = [...presets[preset]]
    }
  },
)

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    keys.value = await listApiKeys()
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void load()
})

function openCreate(): void {
  form.name = ''
  form.preset = 'draft'
  form.scopes = [...presets.draft]
  form.expiryDays = 90
  createVisible.value = true
}

async function submitCreate(): Promise<void> {
  if (!form.name.trim()) {
    ElMessage.warning('请输入密钥名称')
    return
  }
  if (form.scopes.length === 0) {
    ElMessage.warning('请至少选择一个作用域')
    return
  }
  saving.value = true
  try {
    const expiresAt =
      form.expiryDays > 0 ? Date.now() + form.expiryDays * 86_400_000 : null
    const created = await createApiKey({
      name: form.name.trim(),
      scopes: form.scopes,
      expires_at: expiresAt,
    })
    createdToken.value = created.token
    createVisible.value = false
    tokenVisible.value = true
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    saving.value = false
  }
}

async function copyToken(): Promise<void> {
  try {
    await navigator.clipboard.writeText(createdToken.value)
    ElMessage.success('已复制到剪贴板')
  } catch {
    ElMessage.warning('复制失败，请手动选择文本复制')
  }
}

async function revoke(key: ApiKeyItem): Promise<void> {
  try {
    await ElMessageBox.confirm(
      `确定吊销 API Key「${key.name}」（${key.key_prefix}…）吗？吊销后立即生效且不可恢复。`,
      '吊销 API Key',
      { type: 'warning' },
    )
  } catch {
    return
  }
  try {
    await revokeApiKey(key.id)
    ElMessage.success('API Key 已吊销')
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}
</script>

<template>
  <div class="api-keys-page">
    <div class="toolbar">
      <div>
        <div class="eyebrow">Open API · Machine Keys</div>
        <h2 style="margin: 4px 0 0; font-family: var(--font-display); font-size: 22px">
          Open API 密钥
        </h2>
      </div>
      <div style="flex: 1" />
      <span class="eyebrow">有效密钥 {{ activeKeyCount }} 个</span>
      <ElButton @click="load">刷新</ElButton>
      <ElButton type="primary" @click="openCreate">创建密钥</ElButton>
    </div>

    <div class="hint-box">
      供 AI 助手、CI 或脚本通过 <code>Authorization: Bearer ahk_…</code> 调用
      <code>/api/v1/open/*</code>。默认推荐“仅草稿”模板：AI 可创建产品草稿、上传制品与发布草稿，
      由管理员审核发布；如需全自动发布请显式授予 <code>releases:publish</code>（版本发布/撤回）与
      <code>products:publish</code>（产品上架）。密钥明文仅在创建时显示一次。
    </div>

    <div v-if="errorText" class="error-text">{{ errorText }}</div>

    <ElTable v-loading="loading" :data="keys" border stripe empty-text="尚未创建 API Key">
      <ElTableColumn prop="name" label="名称" min-width="150" />
      <ElTableColumn label="Key 前缀" width="140">
        <template #default="{ row }">
          <code class="mono">{{ row.key_prefix }}…</code>
        </template>
      </ElTableColumn>
      <ElTableColumn label="作用域" min-width="260">
        <template #default="{ row }">
          <div class="scope-tags">
            <ElTag
              v-for="scope in row.scopes"
              :key="scope"
              size="small"
              :type="['releases:publish', 'products:publish'].includes(scope) ? 'warning' : 'info'"
            >
              {{ scope }}
            </ElTag>
          </div>
        </template>
      </ElTableColumn>
      <ElTableColumn label="状态" width="90">
        <template #default="{ row }">
          <ElTag :type="statusTypes[keyStatus(row as ApiKeyItem)] ?? 'info'" size="small">
            {{ statusLabels[keyStatus(row as ApiKeyItem)] ?? keyStatus(row as ApiKeyItem) }}
          </ElTag>
        </template>
      </ElTableColumn>
      <ElTableColumn label="过期时间" width="170">
        <template #default="{ row }">
          {{ row.expires_at ? formatDateTime(row.expires_at) : '永不过期' }}
        </template>
      </ElTableColumn>
      <ElTableColumn label="最近使用" width="170">
        <template #default="{ row }">
          {{ row.last_used_at ? formatDateTime(row.last_used_at) : '—' }}
        </template>
      </ElTableColumn>
      <ElTableColumn label="操作" width="100" fixed="right">
        <template #default="{ row }">
          <ElButton
            size="small"
            link
            type="danger"
            :disabled="row.revoked_at !== null"
            @click="revoke(row as ApiKeyItem)"
          >
            吊销
          </ElButton>
        </template>
      </ElTableColumn>
    </ElTable>

    <ElDialog v-model="createVisible" title="创建 API Key" width="620px">
      <ElForm label-position="top">
        <ElFormItem label="名称" required>
          <ElInput v-model="form.name" maxlength="120" placeholder="如：AI 助手 - 固件上传" />
        </ElFormItem>
        <ElFormItem label="权限模板">
          <ElRadioGroup v-model="form.preset">
            <ElRadio value="draft">AI 上传（仅草稿，推荐）</ElRadio>
            <ElRadio value="publish">AI 上传并可发布（版本发布 + 产品上架）</ElRadio>
            <ElRadio value="readonly">只读监控</ElRadio>
            <ElRadio value="custom">自定义</ElRadio>
          </ElRadioGroup>
        </ElFormItem>
        <ElFormItem label="作用域">
          <ElCheckboxGroup
            v-model="form.scopes"
            class="scope-checkboxes"
            @change="form.preset = 'custom'"
          >
            <ElCheckbox v-for="scope in allScopes" :key="scope.value" :value="scope.value">
              {{ scope.label }}
            </ElCheckbox>
          </ElCheckboxGroup>
        </ElFormItem>
        <ElFormItem label="有效期">
          <ElSelect v-model="form.expiryDays" style="width: 220px">
            <ElOption label="30 天" :value="30" />
            <ElOption label="90 天（推荐）" :value="90" />
            <ElOption label="365 天" :value="365" />
            <ElOption label="永不过期（不推荐）" :value="0" />
          </ElSelect>
        </ElFormItem>
      </ElForm>
      <template #footer>
        <ElButton @click="createVisible = false">取消</ElButton>
        <ElButton type="primary" :loading="saving" @click="submitCreate">创建</ElButton>
      </template>
    </ElDialog>

    <ElDialog v-model="tokenVisible" title="请立即保存 API Key" width="640px">
      <p class="warn-text">
        明文 Token 仅显示这一次，关闭后无法再次查看。请妥善保存到环境变量或密钥管理器中，不要提交到代码仓库。
      </p>
      <div class="token-box">
        <ElInput :model-value="createdToken" readonly class="token-input" />
        <ElButton type="primary" @click="copyToken">复制</ElButton>
      </div>
      <template #footer>
        <ElButton type="primary" @click="tokenVisible = false">我已保存</ElButton>
      </template>
    </ElDialog>
  </div>
</template>

<style scoped>
.api-keys-page {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.hint-box {
  background: rgba(8, 20, 46, 0.62);
  border: 1px solid rgba(96, 165, 250, 0.2);
  border-radius: 12px;
  padding: 10px 14px;
  font-size: 13px;
  color: var(--color-ink-muted);
  line-height: 1.7;
}

.mono {
  font-family: var(--font-mono);
  font-size: 12px;
}

.scope-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.scope-checkboxes {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 4px;
}

.warn-text {
  color: #fcd34d;
  font-size: 13px;
  margin: 0 0 12px;
}

.token-box {
  display: flex;
  gap: 8px;
  align-items: center;
}

.token-input {
  font-family: var(--font-mono);
}
</style>
