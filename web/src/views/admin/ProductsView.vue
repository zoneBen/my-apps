<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import {
  ElButton,
  ElInput,
  ElMessage,
  ElMessageBox,
  ElOption,
  ElPagination,
  ElSelect,
  ElTable,
  ElTableColumn,
  ElTag,
} from 'element-plus'
import {
  archiveProduct,
  listProducts,
  publishProduct,
  unpublishProduct,
  type AdminProductListItem,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { formatDate } from '../../utils/format'

const router = useRouter()
const searchText = ref('')
const filters = reactive({
  q: '',
  status: '',
  type: '',
  page: 1,
  page_size: 10,
})
const busyId = ref<string | null>(null)

const { data, isPending, isError, error, refetch } = useQuery({
  queryKey: computed(() => ['admin', 'products', { ...filters }]),
  queryFn: () =>
    listProducts({
      q: filters.q || undefined,
      status: filters.status || undefined,
      type: filters.type || undefined,
      page: filters.page,
      page_size: filters.page_size,
    }),
})

const items = computed<AdminProductListItem[]>(() => data.value?.items ?? [])
const total = computed(() => data.value?.meta.pagination?.total ?? 0)
const errorText = computed(() => getErrorMessage(error.value))

const typeLabels: Record<string, string> = {
  firmware: '固件',
  image: '镜像',
  app: '手机 APP',
  pc: 'PC 程序',
  cli: 'CLI 程序',
}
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

let debounceTimer: number | undefined
function onSearchInput(): void {
  window.clearTimeout(debounceTimer)
  debounceTimer = window.setTimeout(() => {
    filters.q = searchText.value.trim()
    filters.page = 1
  }, 300)
}

watch([() => filters.status, () => filters.type], () => {
  filters.page = 1
})

function goCreate(): void {
  void router.push({ name: 'admin-product-new' })
}

function goEdit(row: AdminProductListItem): void {
  void router.push({ name: 'admin-product-edit', params: { id: row.id } })
}

async function togglePublish(row: AdminProductListItem): Promise<void> {
  busyId.value = row.id
  try {
    if (row.status === 'published') {
      await unpublishProduct(row.id)
      ElMessage.success('已下架')
    } else {
      await publishProduct(row.id)
      ElMessage.success('已发布')
    }
    await refetch()
  } catch (err: unknown) {
    ElMessage.error(getErrorMessage(err))
  } finally {
    busyId.value = null
  }
}

async function archive(row: AdminProductListItem): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定归档产品「${row.name}」吗？`, '归档产品', { type: 'warning' })
  } catch {
    return
  }
  busyId.value = row.id
  try {
    await archiveProduct(row.id)
    ElMessage.success('已归档')
    await refetch()
  } catch (err: unknown) {
    ElMessage.error(getErrorMessage(err))
  } finally {
    busyId.value = null
  }
}
</script>

<template>
  <div class="admin-stack">
    <div class="toolbar">
      <ElInput
        v-model="searchText"
        placeholder="搜索名称或简介…"
        clearable
        style="width: 260px"
        @input="onSearchInput"
        @keyup.enter="filters.q = searchText.trim(); filters.page = 1"
      />
      <ElSelect v-model="filters.status" placeholder="全部状态" clearable style="width: 140px">
        <ElOption label="草稿" value="draft" />
        <ElOption label="已发布" value="published" />
        <ElOption label="已归档" value="archived" />
      </ElSelect>
      <ElSelect v-model="filters.type" placeholder="全部类型" clearable style="width: 150px">
        <ElOption label="固件" value="firmware" />
        <ElOption label="镜像" value="image" />
        <ElOption label="手机 APP" value="app" />
        <ElOption label="PC 程序" value="pc" />
        <ElOption label="CLI 程序" value="cli" />
      </ElSelect>
      <div style="flex: 1" />
      <ElButton type="primary" @click="goCreate">新建产品</ElButton>
    </div>

    <div v-if="isError" class="error-text" style="margin-bottom: 12px">{{ errorText }}</div>

    <div v-if="!isPending && !isError && !items.length" class="empty-state">
      <strong>暂无产品</strong>
      点击右上角“新建产品”创建第一个软件资产。
    </div>

    <div class="product-mobile-list">
      <article v-for="row in items" :key="row.id" class="product-mobile-card">
        <div class="product-mobile-card__head">
          <div class="product-cell__cover">
            <img v-if="row.cover_url" :src="row.cover_url" :alt="row.name" />
            <span v-else>{{ row.name.slice(0, 1) }}</span>
          </div>
          <div class="product-mobile-card__title">
            <strong>{{ row.name }}</strong>
            <span class="muted">{{ row.slug }}</span>
          </div>
          <ElTag :type="statusTypes[row.status] ?? 'info'" size="small">
            {{ statusLabels[row.status] ?? row.status }}
          </ElTag>
        </div>
        <div class="product-mobile-card__meta">
          <span>{{ typeLabels[row.type] ?? row.type }}</span>
          <span v-if="row.featured">优秀</span>
          <span v-if="row.hidden">隐藏</span>
          <span>♥ {{ row.like_count }}</span>
          <span>◉ {{ row.view_count }}</span>
          <span>↓ {{ row.download_count }}</span>
        </div>
        <div class="product-mobile-card__actions">
          <ElButton
            class="mobile-action"
            type="primary"
            plain
            @click="goEdit(row)"
          >
            编辑
          </ElButton>
          <ElButton
            class="mobile-action"
            type="primary"
            :loading="busyId === row.id"
            @click="togglePublish(row)"
          >
            {{
              row.status === 'published'
                ? '下架'
                : row.status === 'archived'
                  ? '重新发布'
                  : '发布'
            }}
          </ElButton>
          <ElButton
            v-if="row.status !== 'archived'"
            class="mobile-action"
            type="danger"
            plain
            :loading="busyId === row.id"
            @click="archive(row)"
          >
            归档
          </ElButton>
        </div>
      </article>
    </div>

    <ElTable v-loading="isPending" :data="items" border stripe empty-text="暂无产品" class="product-table">
      <ElTableColumn label="产品" min-width="240">
        <template #default="{ row }">
          <div class="product-cell">
            <div class="product-cell__cover">
              <img v-if="row.cover_url" :src="row.cover_url" :alt="row.name" />
              <span v-else>{{ row.name.slice(0, 1) }}</span>
            </div>
            <div>
              <strong>{{ row.name }}</strong>
              <div class="muted" style="font-size: 12px">{{ row.slug }}</div>
            </div>
          </div>
        </template>
      </ElTableColumn>
      <ElTableColumn label="类型" width="110">
        <template #default="{ row }">
          {{ typeLabels[row.type] ?? row.type }}
        </template>
      </ElTableColumn>
      <ElTableColumn label="状态" width="100">
        <template #default="{ row }">
          <ElTag :type="statusTypes[row.status] ?? 'info'" size="small">
            {{ statusLabels[row.status] ?? row.status }}
          </ElTag>
        </template>
      </ElTableColumn>
      <ElTableColumn label="隐藏" width="76" align="center">
        <template #default="{ row }">
          <ElTag v-if="row.hidden" size="small" type="info">隐藏</ElTag>
          <span v-else class="muted">—</span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="精选" width="90">
        <template #default="{ row }">
          <ElTag v-if="row.featured" type="warning" size="small">优秀</ElTag>
          <span v-else class="muted">—</span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="数据" width="150">
        <template #default="{ row }">
          <span class="muted" style="font-size: 12px">
            ♥ {{ row.like_count }} · ◉ {{ row.view_count }} · ↓ {{ row.download_count }}
          </span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="更新时间" width="130">
        <template #default="{ row }">{{ formatDate(row.updated_at) }}</template>
      </ElTableColumn>
      <ElTableColumn label="操作" width="220" fixed="right">
        <template #default="{ row }">
          <ElButton size="small" link type="primary" @click="goEdit(row as AdminProductListItem)">编辑</ElButton>
          <ElButton
            size="small"
            link
            type="primary"
            :loading="busyId === row.id"
            @click="togglePublish(row as AdminProductListItem)"
          >
            {{
              row.status === 'published'
                ? '下架'
                : row.status === 'archived'
                  ? '重新发布'
                  : '发布'
            }}
          </ElButton>
          <ElButton
            v-if="row.status !== 'archived'"
            size="small"
            link
            type="danger"
            :loading="busyId === row.id"
            @click="archive(row as AdminProductListItem)"
          >
            归档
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
      />
    </div>
  </div>
</template>

<style scoped>
.admin-stack {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.product-mobile-list {
  display: none;
  flex-direction: column;
  gap: 10px;
}

.product-mobile-card {
  padding: 14px;
  border-radius: 16px;
  border: 1px solid rgba(96, 165, 250, 0.16);
  background: linear-gradient(155deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
}

.product-mobile-card__head {
  display: flex;
  align-items: center;
  gap: 10px;
}

.product-mobile-card__title {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.product-mobile-card__title strong {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: #eef7ff;
}

.product-mobile-card__title span {
  font-size: 12px;
}

.product-mobile-card__meta {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-ink-muted);
}

.product-mobile-card__actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
}

.product-mobile-card__actions .mobile-action {
  min-height: 44px;
  flex: 1;
  min-width: 88px;
  margin-left: 0;
}

@media (max-width: 768px) {
  .product-table {
    display: none;
  }

  .product-mobile-list {
    display: flex;
  }

  .toolbar > .el-input,
  .toolbar > .el-select {
    width: 100% !important;
  }
}

.product-cell {
  display: flex;
  align-items: center;
  gap: 10px;
}

.product-cell__cover {
  width: 44px;
  height: 32px;
  border-radius: 9px;
  background: linear-gradient(140deg, rgba(34, 211, 238, 0.22), rgba(59, 130, 246, 0.14));
  border: 1px solid rgba(34, 211, 238, 0.24);
  color: #9ff3fc;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  font-family: var(--font-display);
  font-size: 14px;
  font-weight: 600;
  flex-shrink: 0;
}

.product-cell__cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
</style>
