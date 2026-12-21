<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import { ElButton, ElTable, ElTableColumn, ElTag } from 'element-plus'
import { getDashboard, getDashboardLive } from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { formatDateTime } from '../../utils/format'

const overviewQuery = useQuery({
  queryKey: ['admin', 'dashboard'],
  queryFn: getDashboard,
  refetchInterval: 15000,
})
const liveQuery = useQuery({
  queryKey: ['admin', 'dashboard', 'live'],
  queryFn: getDashboardLive,
  refetchInterval: 10000,
})

const overview = computed(() => overviewQuery.data.value ?? null)
const live = computed(() => liveQuery.data.value ?? null)
const errorText = computed(() =>
  getErrorMessage(overviewQuery.error.value ?? liveQuery.error.value),
)

const tiles = computed(() => {
  const data = overview.value
  return [
    {
      label: '产品',
      value: data ? `${data.products_published}/${data.products_total}` : '—',
      hint: '已发布 / 总数',
    },
    { label: '实时在线', value: data?.online_total ?? '—', hint: '在线窗口内设备' },
    { label: '当前安装', value: data?.installed_total ?? '—', hint: '未卸载设备' },
    { label: '今日新增安装', value: data?.today_new_installs ?? '—', hint: '今日安装事件' },
    { label: '今日卸载', value: data?.today_uninstalls ?? '—', hint: '今日卸载事件' },
    { label: '今日浏览', value: data?.today_views ?? '—', hint: '小时指标累计' },
    { label: '今日点赞净增', value: data?.today_likes_delta ?? '—', hint: '点赞 - 取消' },
    { label: '今日下载', value: data?.today_downloads ?? '—', hint: '制品下载' },
    { label: '待发布版本', value: data?.draft_releases ?? '—', hint: '草稿状态发布' },
  ]
})

const statusLabels: Record<string, string> = {
  draft: '草稿',
  published: '已发布',
  archived: '已归档',
}
const statusTypes: Record<string, 'info' | 'success' | 'warning'> = {
  draft: 'info',
  published: 'success',
  archived: 'warning',
}

function refresh(): void {
  void overviewQuery.refetch()
  void liveQuery.refetch()
}
</script>

<template>
  <div class="dashboard">
    <div class="dashboard__top">
      <div>
        <div class="eyebrow">Overview</div>
        <p class="dashboard__top-desc">实时掌握产品发布、设备在线与分发数据。</p>
      </div>
      <div class="dashboard__top-actions">
        <RouterLink :to="{ name: 'admin-product-new' }" class="quick-action">新建产品</RouterLink>
        <RouterLink :to="{ name: 'admin-categories' }" class="quick-action">产品分类</RouterLink>
        <a href="/" target="_blank" rel="noopener" class="quick-action">查看公开站 ↗</a>
      </div>
    </div>

    <div v-if="errorText" class="error-text">{{ errorText }}</div>

    <div class="dashboard__stats">
      <div v-for="tile in tiles" :key="tile.label" class="dashboard__tile">
        <span class="eyebrow">{{ tile.label }}</span>
        <strong>{{ tile.value }}</strong>
        <span class="muted">{{ tile.hint }}</span>
      </div>
    </div>

    <section class="admin-page">
      <div class="live-head">
        <div>
          <h2 class="dashboard__live-title">
            产品实时状态
            <span class="live-badge"><i></i>LIVE</span>
          </h2>
          <p>
            每 10 秒自动刷新<template v-if="live?.generated_at">
              · 最近更新 {{ formatDateTime(live.generated_at) }}
            </template>
          </p>
        </div>
        <ElButton size="small" @click="refresh">立即刷新</ElButton>
      </div>

      <div v-if="!(live?.items ?? []).length" class="live-empty muted">暂无产品</div>

      <div class="live-mobile-list">
        <article
          v-for="row in live?.items ?? []"
          :key="row.product_id"
          class="live-mobile-card"
        >
          <div class="live-mobile-card__head">
            <div>
              <strong>{{ row.name }}</strong>
              <div class="muted">{{ row.slug }}</div>
            </div>
            <ElTag :type="statusTypes[row.status] ?? 'info'" size="small">
              {{ statusLabels[row.status] ?? row.status }}
            </ElTag>
          </div>
          <div class="live-mobile-card__metrics">
            <span>在线 <strong>{{ row.online }}</strong></span>
            <span>安装 <strong>{{ row.installed }}</strong></span>
            <span>累计安装 <strong>{{ row.total_installs }}</strong></span>
            <span>卸载 <strong>{{ row.total_uninstalls }}</strong></span>
          </div>
          <div class="live-mobile-card__actions">
            <RouterLink
              :to="{ name: 'admin-product-metrics', params: { id: row.product_id } }"
              class="mobile-link"
            >
              趋势指标
            </RouterLink>
            <RouterLink
              :to="{ name: 'admin-product-devices', params: { id: row.product_id } }"
              class="mobile-link"
            >
              设备
            </RouterLink>
          </div>
        </article>
      </div>

      <ElTable
        v-loading="liveQuery.isPending.value"
        :data="live?.items ?? []"
        size="small"
        empty-text="暂无产品"
        class="live-table"
      >
        <ElTableColumn label="产品" min-width="180">
          <template #default="{ row }">
            <strong>{{ row.name }}</strong>
            <div class="muted" style="font-size: 12px">{{ row.slug }}</div>
          </template>
        </ElTableColumn>
        <ElTableColumn label="状态" width="90">
          <template #default="{ row }">
            <ElTag :type="statusTypes[row.status] ?? 'info'" size="small">
              {{ statusLabels[row.status] ?? row.status }}
            </ElTag>
          </template>
        </ElTableColumn>
        <ElTableColumn prop="online" label="实时在线" width="100" />
        <ElTableColumn prop="installed" label="当前安装" width="100" />
        <ElTableColumn prop="total_installs" label="累计安装" width="100" />
        <ElTableColumn prop="total_uninstalls" label="累计卸载" width="100" />
        <ElTableColumn label="操作" width="170">
          <template #default="{ row }">
            <RouterLink
              :to="{ name: 'admin-product-metrics', params: { id: row.product_id } }"
              class="table-link"
            >
              趋势指标
            </RouterLink>
            <RouterLink
              :to="{ name: 'admin-product-devices', params: { id: row.product_id } }"
              class="table-link"
            >
              设备
            </RouterLink>
          </template>
        </ElTableColumn>
      </ElTable>
    </section>
  </div>
</template>

<style scoped>
.dashboard {
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
}

.dashboard__top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}

.dashboard__top-desc {
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--color-ink-muted);
}

.dashboard__top-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.quick-action {
  display: inline-flex;
  align-items: center;
  height: 32px;
  padding: 0 12px;
  border-radius: 10px;
  border: 1px solid rgba(96, 165, 250, 0.2);
  background: rgba(8, 18, 42, 0.55);
  font-size: 12px;
  color: #b9d6f6;
  transition: border-color var(--duration-fast) var(--ease-out), background var(--duration-fast) var(--ease-out), color var(--duration-fast) var(--ease-out);
}

.quick-action:hover {
  border-color: rgba(34, 211, 238, 0.48);
  background: rgba(34, 211, 238, 0.08);
  color: #9ff3fc;
}

.dashboard__stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
  gap: var(--space-4);
}

.dashboard__tile {
  position: relative;
  overflow: hidden;
  background: linear-gradient(155deg, rgba(15, 32, 70, 0.62), rgba(6, 13, 34, 0.56));
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: 16px;
  padding: var(--space-4);
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  backdrop-filter: blur(14px);
  transition: border-color var(--duration-normal) var(--ease-out), box-shadow var(--duration-normal) var(--ease-out), transform var(--duration-normal) var(--ease-out);
}

.dashboard__tile::before {
  content: "";
  position: absolute;
  top: 0;
  left: 14px;
  right: 14px;
  height: 1px;
  background: linear-gradient(90deg, transparent, rgba(34, 211, 238, 0.55), transparent);
  opacity: 0.55;
}

.dashboard__tile:hover {
  transform: translateY(-2px);
  border-color: rgba(34, 211, 238, 0.36);
  box-shadow: 0 14px 34px rgba(0, 0, 0, 0.35), 0 0 22px rgba(34, 211, 238, 0.1);
}

.dashboard__tile strong {
  font-family: var(--font-mono);
  font-size: 26px;
  line-height: 1.2;
  color: #eafcff;
  text-shadow: 0 0 18px rgba(34, 211, 238, 0.28);
}

.dashboard__tile .muted {
  font-size: 12px;
}

.live-head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 12px;
  margin-bottom: 12px;
}

.table-link {
  color: var(--el-color-primary);
  font-size: 12px;
  margin-right: 10px;
}

.live-mobile-list {
  display: none;
}

.live-empty {
  display: none;
  padding: 24px 0;
  text-align: center;
  font-size: 13px;
}

@media (max-width: 640px) {
  .dashboard__stats {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .dashboard__tile {
    padding: 12px;
  }

  .dashboard__tile strong {
    font-size: 20px;
  }

  .dashboard__top {
    align-items: flex-start;
  }

  .dashboard__top-actions {
    width: 100%;
  }

  .quick-action {
    min-height: 44px;
    flex: 1;
    justify-content: center;
  }

  .live-head {
    flex-direction: column;
    align-items: stretch;
  }

  .live-head .el-button {
    min-height: 44px;
  }

  .live-table {
    display: none;
  }

  .live-empty {
    display: block;
  }

  .live-mobile-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .live-mobile-card {
    padding: 12px;
    border-radius: 14px;
    border: 1px solid rgba(96, 165, 250, 0.16);
    background: rgba(8, 18, 42, 0.5);
  }

  .live-mobile-card__head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 8px;
  }

  .live-mobile-card__head .muted {
    font-size: 12px;
  }

  .live-mobile-card__metrics {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
    margin-top: 10px;
    font-size: 12px;
    color: var(--color-ink-muted);
  }

  .live-mobile-card__metrics strong {
    font-family: var(--font-mono);
    color: #eafcff;
  }

  .live-mobile-card__actions {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }

  .mobile-link {
    min-height: 44px;
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 10px;
    border: 1px solid rgba(96, 165, 250, 0.2);
    background: rgba(8, 18, 42, 0.55);
    font-size: 13px;
    color: #8eedfa;
  }
}
</style>
