<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import {
  ElButton,
  ElDatePicker,
  ElDialog,
  ElInput,
  ElOption,
  ElPagination,
  ElSelect,
  ElTable,
  ElTableColumn,
  ElTag,
} from 'element-plus'
import { auditExportUrl, listAuditLogs, type AuditItem } from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { formatDateTime } from '../../utils/format'

const commonActions = [
  'auth.login',
  'auth.login_failed',
  'auth.password.change',
  'auth.mfa.enable',
  'auth.mfa.disable',
  'product.create',
  'product.update',
  'product.publish',
  'product.unpublish',
  'product.archive',
  'product.featured',
  'category.create',
  'category.update',
  'category.delete',
  'release.create',
  'release.update',
  'release.delete',
  'release.publish',
  'release.yank',
  'release.artifact.add',
  'release.artifact.delete',
  'channel.create',
  'channel.update',
  'channel.delete',
  'api_key.create',
  'api_key.update',
  'api_key.revoke',
  'settings.update',
]
const resourceTypes = ['admin', 'product', 'release', 'category', 'channel', 'api_key', 'settings']

const filters = reactive({
  action: '',
  actor_type: '',
  resource_type: '',
  actor_id: '',
  page: 1,
  page_size: 20,
})
const dateRange = ref<[string, string] | null>(null)
const items = ref<AuditItem[]>([])
const total = ref(0)
const loading = ref(false)
const errorText = ref('')
const detailVisible = ref(false)
const selectedItem = ref<AuditItem | null>(null)

function dayBoundary(date: string, endOfDay: boolean): number | undefined {
  const parts = date.split('-').map(Number)
  if (parts.length !== 3 || parts.some((part) => !Number.isFinite(part))) return undefined
  const [year, month, day] = parts as [number, number, number]
  if (endOfDay) return new Date(year, month - 1, day, 23, 59, 59, 999).getTime()
  return new Date(year, month - 1, day, 0, 0, 0, 0).getTime()
}

function currentQuery() {
  const from = dateRange.value?.[0] ? dayBoundary(dateRange.value[0], false) : undefined
  const to = dateRange.value?.[1] ? dayBoundary(dateRange.value[1], true) : undefined
  return {
    action: filters.action.trim() || undefined,
    actor_type: filters.actor_type || undefined,
    resource_type: filters.resource_type || undefined,
    actor_id: filters.actor_id.trim() || undefined,
    from,
    to,
  }
}

function openDetail(item: AuditItem): void {
  selectedItem.value = item
  detailVisible.value = true
}

const actorLabels: Record<string, string> = {
  admin: '管理员',
  api_key: 'API Key',
  system: '系统',
}

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    const result = await listAuditLogs({
      ...currentQuery(),
      page: filters.page,
      page_size: filters.page_size,
    })
    items.value = result.items
    total.value = result.meta.pagination?.total ?? 0
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

function search(): void {
  filters.page = 1
  void load()
}

function exportCsv(): void {
  const link = document.createElement('a')
  link.href = auditExportUrl(currentQuery())
  link.download = 'audit-logs.csv'
  document.body.appendChild(link)
  link.click()
  link.remove()
}

onMounted(() => {
  void load()
})
</script>

<template>
  <div class="audit-page">
    <div class="toolbar audit-toolbar">
      <ElSelect
        v-model="filters.action"
        placeholder="动作（可选择或输入）"
        clearable
        filterable
        allow-create
        default-first-option
        style="width: 230px"
        @change="search"
      >
        <ElOption v-for="action in commonActions" :key="action" :label="action" :value="action" />
      </ElSelect>
      <ElSelect
        v-model="filters.actor_type"
        placeholder="操作者类型"
        clearable
        style="width: 140px"
        @change="search"
      >
        <ElOption label="管理员" value="admin" />
        <ElOption label="API Key" value="api_key" />
        <ElOption label="系统" value="system" />
      </ElSelect>
      <ElSelect
        v-model="filters.resource_type"
        placeholder="资源类型"
        clearable
        style="width: 140px"
        @change="search"
      >
        <ElOption
          v-for="resource in resourceTypes"
          :key="resource"
          :label="resource"
          :value="resource"
        />
      </ElSelect>
      <ElInput
        v-model="filters.actor_id"
        placeholder="操作者 ID"
        clearable
        style="width: 180px"
        @keyup.enter="search"
      />
      <ElDatePicker
        v-model="dateRange"
        type="daterange"
        value-format="YYYY-MM-DD"
        start-placeholder="开始日期"
        end-placeholder="结束日期"
        style="width: 240px"
        @change="search"
      />
      <ElButton type="primary" @click="search">查询</ElButton>
      <ElButton @click="load">刷新</ElButton>
      <ElButton @click="exportCsv">导出 CSV</ElButton>
    </div>

    <div v-if="errorText" class="error-text" style="margin-bottom: 12px">{{ errorText }}</div>

    <ElTable v-loading="loading" :data="items" border stripe size="small" empty-text="暂无审计记录">
      <ElTableColumn label="时间" width="170">
        <template #default="{ row }">{{ formatDateTime(row.created_at) }}</template>
      </ElTableColumn>
      <ElTableColumn label="操作者" width="110">
        <template #default="{ row }">
          <ElTag size="small" type="info">{{ actorLabels[row.actor_type] ?? row.actor_type }}</ElTag>
        </template>
      </ElTableColumn>
      <ElTableColumn prop="action" label="动作" width="180" />
      <ElTableColumn label="资源" width="150">
        <template #default="{ row }">
          <span class="muted" style="font-size: 12px">
            {{ row.resource_type }}<template v-if="row.resource_id">#{{ row.resource_id.slice(0, 8) }}</template>
          </span>
        </template>
      </ElTableColumn>
      <ElTableColumn prop="summary" label="摘要" min-width="220" show-overflow-tooltip />
      <ElTableColumn label="操作" width="80" fixed="right">
        <template #default="{ row }">
          <ElButton size="small" link type="primary" @click="openDetail(row as AuditItem)">
            详情
          </ElButton>
        </template>
      </ElTableColumn>
    </ElTable>

    <div style="display: flex; justify-content: flex-end; margin-top: 16px">
      <ElPagination
        v-model:current-page="filters.page"
        :page-size="filters.page_size"
        :total="total"
        layout="total, prev, pager, next"
        background
        @current-change="load"
      />
    </div>

    <ElDialog v-model="detailVisible" title="审计详情" width="620px">
      <div v-if="selectedItem" class="audit-detail">
        <div class="audit-detail__grid">
          <div>
            <span class="eyebrow">时间</span>
            <strong>{{ formatDateTime(selectedItem.created_at) }}</strong>
          </div>
          <div>
            <span class="eyebrow">操作者</span>
            <strong>{{ actorLabels[selectedItem.actor_type] ?? selectedItem.actor_type }}</strong>
          </div>
          <div>
            <span class="eyebrow">动作</span>
            <strong>{{ selectedItem.action }}</strong>
          </div>
          <div>
            <span class="eyebrow">资源</span>
            <strong>
              {{ selectedItem.resource_type }}
              <template v-if="selectedItem.resource_id">
                #{{ selectedItem.resource_id }}
              </template>
            </strong>
          </div>
        </div>
        <div class="audit-detail__summary">
          <span class="eyebrow">摘要</span>
          <p>{{ selectedItem.summary }}</p>
        </div>
        <div>
          <span class="eyebrow">附加详情</span>
          <pre v-if="selectedItem.detail !== null && selectedItem.detail !== undefined" class="audit-detail__json">{{ JSON.stringify(selectedItem.detail, null, 2) }}</pre>
          <p v-else class="muted audit-detail__empty">该记录没有附加详情。</p>
        </div>
      </div>
      <template #footer>
        <ElButton type="primary" @click="detailVisible = false">关闭</ElButton>
      </template>
    </ElDialog>
  </div>
</template>

<style scoped>
.audit-page {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.audit-toolbar {
  flex-wrap: wrap;
}

.audit-detail {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.audit-detail__grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.audit-detail__grid > div,
.audit-detail__summary {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 10px 12px;
  border-radius: 12px;
  border: 1px solid rgba(96, 165, 250, 0.14);
  background: rgba(6, 14, 34, 0.46);
}

.audit-detail__grid strong {
  font-size: 13px;
  font-weight: 500;
  color: #dcecff;
  word-break: break-all;
}

.audit-detail__summary p {
  margin: 0;
  font-size: 13px;
  line-height: 1.7;
  color: #b7cbea;
}

.audit-detail__json {
  margin: 8px 0 0;
  padding: 12px 14px;
  max-height: 300px;
  overflow: auto;
  border-radius: 12px;
  border: 1px solid rgba(96, 165, 250, 0.16);
  background: rgba(2, 8, 20, 0.72);
  font-family: var(--font-mono);
  font-size: 11.5px;
  line-height: 1.65;
  color: #cfe9ff;
  white-space: pre-wrap;
  word-break: break-word;
}

.audit-detail__empty {
  margin: 8px 0 0;
  font-size: 13px;
}

@media (max-width: 640px) {
  .audit-detail__grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
