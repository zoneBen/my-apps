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
          <span class="product-card__stat">
            <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
              <path
                d="M8 13.2S2.8 10.4 2.8 6.5a2.7 2.7 0 0 1 5.2-.9 2.7 2.7 0 0 1 5.2.9c0 3.9-5.2 6.7-5.2 6.7Z"
                stroke="currentColor"
                stroke-width="1.25"
                stroke-linejoin="round"
              />
            </svg>
            {{ formatCount(product.like_count) }}
          </span>
          <span class="product-card__stat">
            <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
              <path
                d="M1.8 8S4 3.8 8 3.8 14.2 8 14.2 8 12 12.2 8 12.2 1.8 8 1.8 8Z"
                stroke="currentColor"
                stroke-width="1.25"
              />
              <circle cx="8" cy="8" r="1.7" stroke="currentColor" stroke-width="1.25" />
            </svg>
            {{ formatCount(product.view_count) }}
          </span>
          <span class="product-card__stat">
            <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
              <path
                d="M8 2.5v7.2m0 0 2.7-2.7M8 9.7 5.3 7M3 13h10"
                stroke="currentColor"
                stroke-width="1.25"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
            {{ formatCount(product.download_count) }}
          </span>
        </div>
        <span v-if="rank" class="hot-item__rank">#{{ rank }}</span>
      </div>
    </div>
  </RouterLink>
</template>
