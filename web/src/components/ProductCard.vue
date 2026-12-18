<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import type { ProductCard as ProductCardData } from '../api/public'
import { formatCount, formatDate } from '../utils/format'

const props = defineProps<{
  product: ProductCardData
  rank?: number
  featured?: boolean
}>()

const typeLabels: Record<string, string> = {
  firmware: '固件',
  image: '镜像',
  app: 'APP',
  pc: 'PC 程序',
  cli: 'CLI',
}

const typeLabel = computed(() => typeLabels[props.product.type] ?? props.product.type)
const placeholder = computed(() => props.product.name.slice(0, 2) || 'AH')
</script>

<template>
  <RouterLink
    :to="{ name: 'product-detail', params: { slug: product.slug } }"
    class="product-card"
    :class="{ 'product-card--featured': featured }"
  >
    <div class="product-card__media">
      <img
        v-if="product.cover_url"
        :src="product.cover_url"
        :alt="product.name"
        loading="lazy"
      />
      <span v-else class="product-card__placeholder">{{ placeholder }}</span>
      <span class="product-card__type">{{ typeLabel }}</span>
    </div>
    <div class="product-card__body">
      <div class="eyebrow">
        {{ product.latest_version ? `v${product.latest_version}` : formatDate(product.published_at) }}
      </div>
      <h3 class="product-card__title">{{ product.name }}</h3>
      <p class="product-card__summary">{{ product.summary || '暂无简介' }}</p>
      <div class="product-card__footer">
        <div class="product-card__stats">
          <span>♥ {{ formatCount(product.like_count) }}</span>
          <span>◉ {{ formatCount(product.view_count) }}</span>
        </div>
        <span v-if="rank" class="hot-item__rank">#{{ rank }}</span>
      </div>
    </div>
  </RouterLink>
</template>
