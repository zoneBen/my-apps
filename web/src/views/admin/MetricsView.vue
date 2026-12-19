<script setup lang="ts">
import { computed, ref } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import { ElButton } from 'element-plus'
import MetricsChart from '../../components/MetricsChart.vue'
import { getProduct, getProductMetrics } from '../../api/admin'
import { getErrorMessage } from '../../api/http'

type RangeKey = '24h' | '7d' | '30d'

const route = useRoute()
const productId = computed(() => (typeof route.params.id === 'string' ? route.params.id : ''))
const range = ref<RangeKey>('7d')

const rangeOptions: Array<{ value: RangeKey; label: string }> = [
  { value: '24h', label: '近 24 小时' },
  { value: '7d', label: '近 7 天' },
  { value: '30d', label: '近 30 天' },
]

const rangeConfig = computed(() => {
  if (range.value === '24h') return { ms: 86_400_000, interval: 'hour' as const }
  if (range.value === '30d') return { ms: 30 * 86_400_000, interval: 'day' as const }
  return { ms: 7 * 86_400_000, interval: 'hour' as const }
})

const productQuery = useQuery({
  queryKey: computed(() => ['admin', 'product', productId.value]),
  queryFn: () => getProduct(productId.value),
})
const metricsQuery = useQuery({
  queryKey: computed(() => ['admin', 'product', productId.value, 'metrics', range.value]),
  queryFn: () => {
    const to = Date.now()
    const from = to - rangeConfig.value.ms
    return getProductMetrics(productId.value, {
      from,
      to,
      interval: rangeConfig.value.interval,
    })
  },
})

const productName = computed(() => productQuery.data.value?.name ?? '')
const metrics = computed(() => metricsQuery.data.value ?? null)
const errorText = computed(() =>
  getErrorMessage(productQuery.error.value ?? metricsQuery.error.value),
)

function pad(value: number): string {
  return String(value).padStart(2, '0')
}

function formatBucket(ms: number, interval: string): string {
  const date = new Date(ms)
  const monthDay = `${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
  return interval === 'day' ? monthDay : `${monthDay} ${pad(date.getHours())}:00`
}

const labels = computed(() =>
  (metrics.value?.items ?? []).map((point) =>
    formatBucket(point.bucket_start_ms, metrics.value?.interval ?? 'hour'),
  ),
)
const trafficSeries = computed(() => {
  const items = metrics.value?.items ?? []
  return [
    { name: '浏览', color: '#38bdf8', values: items.map((point) => point.views) },
    { name: '下载', color: '#22d3ee', values: items.map((point) => point.downloads) },
    { name: '新增安装', color: '#a78bfa', values: items.map((point) => point.new_installs) },
  ]
})
const onlineSeries = computed(() => {
  const items = metrics.value?.items ?? []
  return [
    {
      name: '平均在线',
      color: '#38bdf8',
      values: items.map((point) => Number(point.avg_online.toFixed(2))),
    },
    { name: '峰值在线', color: '#fbbf24', values: items.map((point) => point.peak_online) },
  ]
})
</script>

<template>
  <div class="metrics-page">
    <div class="metrics-header">
      <div>
        <RouterLink :to="{ name: 'admin-dashboard' }" class="back-link">← 返回数据概览</RouterLink>
        <h2>{{ productName || '产品' }} · 趋势指标</h2>
      </div>
      <div class="metrics-actions">
        <ElButton
          v-for="option in rangeOptions"
          :key="option.value"
          size="small"
          :type="range === option.value ? 'primary' : 'info'"
          :plain="range !== option.value"
          @click="range = option.value"
        >
          {{ option.label }}
        </ElButton>
        <RouterLink
          :to="{ name: 'admin-product-devices', params: { id: productId } }"
          class="btn-link"
        >
          <ElButton size="small">查看设备</ElButton>
        </RouterLink>
      </div>
    </div>

    <div v-if="errorText" class="error-text">{{ errorText }}</div>

    <div class="metrics-grid">
      <section class="panel-card">
        <h3>访问与安装趋势</h3>
        <p class="muted" style="font-size: 12px; margin: 0 52px 8px 0">
          数据来自小时/天聚合表（{{ metrics?.interval === 'day' ? '按天' : '按小时' }}）
        </p>
        <MetricsChart :labels="labels" :series="trafficSeries" />
      </section>
      <section class="panel-card">
        <h3>在线设备趋势</h3>
        <p class="muted" style="font-size: 12px; margin: 0 52px 8px 0">
          平均在线与峰值在线（每分钟采样聚合）
        </p>
        <MetricsChart :labels="labels" :series="onlineSeries" />
      </section>
    </div>
  </div>
</template>

<style scoped>
.metrics-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.metrics-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: 16px;
  flex-wrap: wrap;
}

.metrics-header h2 {
  margin: 6px 0 0;
  font-family: var(--font-display);
  font-size: 24px;
}

.back-link {
  font-size: 13px;
  color: var(--color-ink-muted);
}

.metrics-actions {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}

.btn-link {
  display: inline-flex;
}

.metrics-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.panel-card {
  background: linear-gradient(158deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: var(--radius-md);
  padding: var(--space-5);
  backdrop-filter: blur(16px);
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.3);
}

.panel-card h3 {
  margin: 0 0 6px;
  font-size: 16px;
}
</style>
