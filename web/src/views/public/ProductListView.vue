<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import ProductCard from '../../components/ProductCard.vue'
import SkeletonCard from '../../components/SkeletonCard.vue'
import {
  fetchCategories,
  fetchProducts,
  type PublicCategory,
} from '../../api/public'
import { getErrorMessage } from '../../api/http'
import { buildCategoryTree, flattenCategoryTree } from '../../utils/category'

const PAGE_SIZE = 12

const route = useRoute()
const router = useRouter()

function queryString(value: unknown): string {
  return typeof value === 'string' ? value : ''
}

function queryPage(value: unknown): number {
  const parsed = Number.parseInt(queryString(value), 10)
  return Number.isFinite(parsed) && parsed >= 1 ? parsed : 1
}

const search = ref(queryString(route.query.q))
const type = ref(queryString(route.query.type))
const category = ref(queryString(route.query.category))
const sort = ref(queryString(route.query.sort) || 'latest')
const page = ref(queryPage(route.query.page))
const categories = ref<PublicCategory[]>([])
const loadError = ref('')

const filters = computed(() => ({
  q: search.value.trim(),
  type: type.value,
  category: category.value,
  sort: sort.value,
  page: page.value,
}))

const { data, isPending, isError, error, refetch } = useQuery({
  queryKey: ['public', 'products', filters],
  queryFn: () =>
    fetchProducts({
      q: filters.value.q || undefined,
      type: filters.value.type || undefined,
      category: filters.value.category || undefined,
      sort: filters.value.sort,
      page: filters.value.page,
      page_size: PAGE_SIZE,
    }),
})

const items = computed(() => data.value?.data.items ?? [])
const pagination = computed(() => data.value?.meta.pagination ?? null)
const total = computed(() => pagination.value?.total ?? items.value.length)
const totalPages = computed(() => pagination.value?.total_pages ?? 0)
const errorMessage = computed(() => getErrorMessage(error.value))
const categoryOptions = computed(() => flattenCategoryTree(buildCategoryTree(categories.value)))
const hasActiveFilters = computed(
  () =>
    search.value.trim() !== '' ||
    type.value !== '' ||
    category.value !== '' ||
    sort.value !== 'latest',
)

let debounceTimer: number | undefined

function syncUrl(): void {
  const query: Record<string, string> = {}
  if (search.value.trim()) query.q = search.value.trim()
  if (type.value) query.type = type.value
  if (category.value) query.category = category.value
  if (sort.value && sort.value !== 'latest') query.sort = sort.value
  if (page.value > 1) query.page = String(page.value)
  void router.replace({ query })
}

function handleSearchInput(): void {
  window.clearTimeout(debounceTimer)
  debounceTimer = window.setTimeout(() => {
    page.value = 1
    syncUrl()
  }, 300)
}

function goToPage(nextPage: number): void {
  if (nextPage < 1 || (totalPages.value > 0 && nextPage > totalPages.value)) return
  page.value = nextPage
  syncUrl()
}

function clearFilters(): void {
  search.value = ''
  type.value = ''
  category.value = ''
  sort.value = 'latest'
  page.value = 1
  syncUrl()
}

watch([type, category, sort], () => {
  page.value = 1
  syncUrl()
})

onMounted(async () => {
  try {
    const result = await fetchCategories()
    categories.value = result.data.items
  } catch (err: unknown) {
    loadError.value = getErrorMessage(err)
  }
})

onBeforeUnmount(() => {
  window.clearTimeout(debounceTimer)
})
</script>

<template>
  <div class="container">
    <header class="page-head">
      <div>
        <div class="eyebrow">Catalog</div>
        <h1>产品列表</h1>
      </div>
      <span class="eyebrow">共 {{ total }} 个产品</span>
    </header>

    <div class="toolbar" role="search">
      <label class="search-field">
        <svg viewBox="0 0 20 20" fill="none" aria-hidden="true">
          <circle cx="9" cy="9" r="5.4" stroke="currentColor" stroke-width="1.4" />
          <path d="m13.2 13.2 3.3 3.3" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
        </svg>
        <input
          v-model="search"
          type="search"
          placeholder="搜索产品名称或简介…"
          aria-label="搜索产品"
          @input="handleSearchInput"
          @keyup.enter="syncUrl"
        />
      </label>
      <select v-model="type" aria-label="按类型筛选">
        <option value="">全部类型</option>
        <option value="firmware">固件</option>
        <option value="image">镜像</option>
        <option value="app">手机 APP</option>
        <option value="pc">PC 程序</option>
        <option value="cli">CLI 程序</option>
      </select>
      <select v-model="category" aria-label="按分类筛选">
        <option value="">全部分类</option>
        <option
          v-for="option in categoryOptions"
          :key="option.category.id"
          :value="option.category.slug"
        >
          {{ '\u3000'.repeat(option.depth) }}{{ option.category.name }}
        </option>
      </select>
      <select v-model="sort" aria-label="排序方式">
        <option value="latest">最新发布</option>
        <option value="hot">最火</option>
        <option value="likes">最多点赞</option>
        <option value="views">最多浏览</option>
        <option value="downloads">最多下载</option>
      </select>
      <button
        v-if="hasActiveFilters"
        class="btn btn--ghost toolbar__clear"
        type="button"
        @click="clearFilters"
      >
        清空筛选
      </button>
    </div>
    <div v-if="loadError" class="error-text" style="margin-bottom: 12px">{{ loadError }}</div>

    <div v-if="isPending" class="product-grid" aria-busy="true" aria-label="正在加载产品">
      <SkeletonCard v-for="n in 6" :key="n" />
    </div>
    <div v-else-if="isError" class="empty-state">
      <strong>加载失败</strong>
      <span class="error-text">{{ errorMessage }}</span>
      <div class="empty-state__actions">
        <button class="btn" type="button" @click="refetch()">重新加载</button>
      </div>
    </div>
    <template v-else-if="items.length">
      <div class="product-grid">
        <ProductCard v-for="product in items" :key="product.id" :product="product" />
      </div>

      <nav v-if="totalPages > 1" class="pagination" aria-label="产品分页">
        <button class="btn" type="button" :disabled="page <= 1" @click="goToPage(page - 1)">
          ← 上一页
        </button>
        <span class="eyebrow">第 {{ page }} / {{ totalPages }} 页</span>
        <button
          class="btn"
          type="button"
          :disabled="page >= totalPages"
          @click="goToPage(page + 1)"
        >
          下一页 →
        </button>
      </nav>
    </template>
    <div v-else class="empty-state">
      <strong>没有找到匹配的产品</strong>
      {{ hasActiveFilters ? '换个关键词，或清空筛选条件再试试。' : '产品发布后会自动出现在这里。' }}
      <div v-if="hasActiveFilters" class="empty-state__actions">
        <button class="btn" type="button" @click="clearFilters">清空筛选</button>
      </div>
    </div>
  </div>
</template>
