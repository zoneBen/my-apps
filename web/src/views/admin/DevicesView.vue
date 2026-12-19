<script setup lang="ts">
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import {
  ElButton,
  ElInput,
  ElOption,
  ElPagination,
  ElSelect,
  ElTable,
  ElTableColumn,
  ElTag,
} from 'element-plus'
import { getProduct, listDeviceEvents, listDevices } from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { formatDateTime } from '../../utils/format'

const route = useRoute()
const productId = computed(() => (typeof route.params.id === 'string' ? route.params.id : ''))

const productQuery = useQuery({
  queryKey: computed(() => ['admin', 'product', productId.value]),
  queryFn: () => getProduct(productId.value),
})
const productName = computed(() => productQuery.data.value?.name ?? '')

const searchText = ref('')
const filters = reactive({
  online: '',
  q: '',
  page: 1,
  page_size: 20,
})

const devicesQuery = useQuery({
  queryKey: computed(() => ['admin', 'product', productId.value, 'devices', { ...filters }]),
  queryFn: () =>
    listDevices(productId.value, {
      online: filters.online === '' ? undefined : filters.online === 'true',
      q: filters.q || undefined,
      page: filters.page,
      page_size: filters.page_size,
    }),
})
const devices = computed(() => devicesQuery.data.value?.items ?? [])
const total = computed(() => devicesQuery.data.value?.meta.pagination?.total ?? 0)

const eventPage = reactive({ page: 1, page_size: 20 })
const eventsQuery = useQuery({
  queryKey: computed(() => [
    'admin',
    'product',
    productId.value,
    'events',
    { ...eventPage },
  ]),
  queryFn: () => listDeviceEvents(productId.value, { ...eventPage }),
})
const events = computed(() => eventsQuery.data.value?.items ?? [])
const eventsTotal = computed(() => eventsQuery.data.value?.meta.pagination?.total ?? 0)

const errorText = computed(() =>
  getErrorMessage(devicesQuery.error.value ?? eventsQuery.error.value),
)

const stateLabels: Record<string, string> = {
  online: '在线',
  offline: '离线',
  uninstalled: '已卸载',
}
const stateTypes: Record<string, 'success' | 'info' | 'warning'> = {
  online: 'success',
  offline: 'info',
  uninstalled: 'warning',
}
const eventLabels: Record<string, string> = {
  install: '安装',
  uninstall: '卸载',
  upgrade: '升级',
}

let debounceTimer: number | undefined
function onSearchInput(): void {
  window.clearTimeout(debounceTimer)
  debounceTimer = window.setTimeout(() => {
    filters.q = searchText.value.trim()
    filters.page = 1
  }, 300)
}

watch(
  () => filters.online,
  () => {
    filters.page = 1
  },
)

onBeforeUnmount(() => {
  window.clearTimeout(debounceTimer)
})

function refresh(): void {
  void devicesQuery.refetch()
  void eventsQuery.refetch()
}
</script>

<template>
  <div class="devices-page">
    <div class="devices-header">
      <div>
        <RouterLink :to="{ name: 'admin-dashboard' }" class="back-link">
          ← 返回数据概览
        </RouterLink>
        <h2>{{ productName || '产品' }} · 设备管理</h2>
      </div>
      <div class="header-actions">
        <RouterLink
          :to="{ name: 'admin-product-metrics', params: { id: productId } }"
          class="btn-link"
        >
          <ElButton>趋势指标</ElButton>
        </RouterLink>
        <ElButton type="primary" @click="refresh">刷新</ElButton>
      </div>
    </div>

    <div v-if="errorText" class="error-text">{{ errorText }}</div>

    <section class="panel-card">
      <div class="toolbar">
        <ElInput
          v-model="searchText"
          placeholder="搜索 device_id…"
          clearable
          style="width: 240px"
          @input="onSearchInput"
          @keyup.enter="filters.q = searchText.trim(); filters.page = 1"
        />
        <ElSelect v-model="filters.online" placeholder="全部状态" clearable style="width: 140px">
          <ElOption label="仅在线" value="true" />
          <ElOption label="离线 / 已卸载" value="false" />
        </ElSelect>
        <div style="flex: 1" />
        <span class="eyebrow">共 {{ total }} 台设备</span>
      </div>

      <ElTable :data="devices" size="small" border stripe empty-text="暂无设备上报">
        <ElTableColumn prop="device_id" label="设备 ID" min-width="180" />
        <ElTableColumn label="状态" width="90">
          <template #default="{ row }">
            <ElTag :type="stateTypes[row.state] ?? 'info'" size="small">
              {{ stateLabels[row.state] ?? row.state }}
            </ElTag>
          </template>
        </ElTableColumn>
        <ElTableColumn label="平台 / 架构" width="140">
          <template #default="{ row }">
            {{ row.platform }} / {{ row.arch }}
          </template>
        </ElTableColumn>
        <ElTableColumn label="当前版本" width="100">
          <template #default="{ row }">{{ row.current_version || '—' }}</template>
        </ElTableColumn>
        <ElTableColumn label="OS 版本" width="120">
          <template #default="{ row }">{{ row.os_version || '—' }}</template>
        </ElTableColumn>
        <ElTableColumn label="最近心跳" width="170">
          <template #default="{ row }">{{ formatDateTime(row.last_seen_at) }}</template>
        </ElTableColumn>
        <ElTableColumn label="安装时间" width="170">
          <template #default="{ row }">{{ formatDateTime(row.installed_at) }}</template>
        </ElTableColumn>
      </ElTable>

      <div style="display: flex; justify-content: flex-end; margin-top: 14px">
        <ElPagination
          v-model:current-page="filters.page"
          :page-size="filters.page_size"
          :total="total"
          layout="total, prev, pager, next"
          background
        />
      </div>
    </section>

    <section class="panel-card">
      <h3 style="margin: 0 0 12px; font-size: 16px">设备事件（安装 / 卸载 / 升级）</h3>
      <ElTable :data="events" size="small" border empty-text="暂无设备事件">
        <ElTableColumn label="时间" width="170">
          <template #default="{ row }">{{ formatDateTime(row.occurred_at) }}</template>
        </ElTableColumn>
        <ElTableColumn label="类型" width="90">
          <template #default="{ row }">
            <ElTag size="small" type="info">
              {{ eventLabels[row.event_type] ?? row.event_type }}
            </ElTag>
          </template>
        </ElTableColumn>
        <ElTableColumn prop="device_id" label="设备 ID" min-width="180" />
        <ElTableColumn label="版本变化" min-width="160">
          <template #default="{ row }">
            <span class="muted">
              {{ row.from_version || '—' }} → {{ row.to_version || '—' }}
            </span>
          </template>
        </ElTableColumn>
      </ElTable>
      <div style="display: flex; justify-content: flex-end; margin-top: 14px">
        <ElPagination
          v-model:current-page="eventPage.page"
          :page-size="eventPage.page_size"
          :total="eventsTotal"
          layout="total, prev, pager, next"
          background
          small
        />
      </div>
    </section>
  </div>
</template>

<style scoped>
.devices-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.devices-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: 16px;
  flex-wrap: wrap;
}

.devices-header h2 {
  margin: 6px 0 0;
  font-family: var(--font-display);
  font-size: 24px;
}

.back-link {
  font-size: 13px;
  color: var(--color-ink-muted);
}

.header-actions {
  display: flex;
  gap: 8px;
  align-items: center;
}

.btn-link {
  display: inline-flex;
}

.panel-card {
  background: linear-gradient(158deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: var(--radius-md);
  padding: var(--space-5);
  backdrop-filter: blur(16px);
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.3);
}
</style>
