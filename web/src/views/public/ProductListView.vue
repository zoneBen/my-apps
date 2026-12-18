<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import ProductCard from '../../components/ProductCard.vue'
import { fetchProducts } from '../../api/public'
import { getErrorMessage } from '../../api/http'

const route = useRoute()
const router = useRouter()

function queryString(value: unknown): string {
  return typeof value === 'string' ? value : ''
}

const search = ref(queryString(route.query.q))
const type = ref(queryString(route.query.type))
const sort = ref(queryString(route.query.sort) || 'latest')

const filters = computed(() => ({
  q: search.value.trim(),
  type: type.value,
  sort: sort.value,
}))

const { data, isPending, isError, error } = useQuery({
  queryKey: ['public', 'products', filters],
  queryFn: () =>
    fetchProducts({
      q: filters.value.q || undefined,
      type: filters.value.type || undefined,
      sort: filters.value.sort,
      page: 1,
      page_size: 20,
    }),
})

const items = computed(() => data.value?.data.items ?? [])
const total = computed(() => data.value?.meta.pagination?.total ?? items.value.length)
const errorMessage = computed(() => getErrorMessage(error.value))

let debounceTimer: number | undefined

function syncUrl(): void {
  const query: Record<string, string> = {}
  if (search.value.trim()) query.q = search.value.trim()
  if (type.value) query.type = type.value
  if (sort.value && sort.value !== 'latest') query.sort = sort.value
  void router.replace({ query })
}

function handleSearchInput(): void {
  window.clearTimeout(debounceTimer)
  debounceTimer = window.setTimeout(syncUrl, 300)
}

watch([type, sort], syncUrl)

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
      <input
        v-model="search"
        type="search"
        placeholder="搜索产品名称或简介…"
        aria-label="搜索产品"
        @input="handleSearchInput"
        @keyup.enter="syncUrl"
      />
      <select v-model="type" aria-label="按类型筛选">
        <option value="">全部类型</option>
        <option value="firmware">固件</option>
        <option value="image">镜像</option>
        <option value="app">手机 APP</option>
        <option value="pc">PC 程序</option>
        <option value="cli">CLI 程序</option>
      </select>
      <select v-model="sort" aria-label="排序方式">
        <option value="latest">最新发布</option>
        <option value="hot">最火</option>
        <option value="likes">最多点赞</option>
        <option value="views">最多浏览</option>
        <option value="downloads">最多下载</option>
      </select>
    </div>

    <div v-if="isPending" class="empty-state">正在加载产品…</div>
    <div v-else-if="isError" class="empty-state">
      <strong>加载失败</strong>
      <span class="error-text">{{ errorMessage }}</span>
    </div>
    <template v-else-if="items.length">
      <div class="product-grid">
        <ProductCard v-for="product in items" :key="product.id" :product="product" />
      </div>
    </template>
    <div v-else class="empty-state">
      <strong>没有找到匹配的产品</strong>
      换个关键词，或清空筛选条件再试试。产品发布后会自动出现在这里。
    </div>
  </div>
</template>
