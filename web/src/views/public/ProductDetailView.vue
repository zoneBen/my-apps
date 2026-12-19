<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import {
  fetchProductDetail,
  fetchProductReleases,
  likeProduct,
  reportProductView,
  unlikeProduct,
} from '../../api/public'
import { getErrorMessage } from '../../api/http'
import { useVisitorStore } from '../../stores/visitor'
import { formatBytes, formatCount, formatDate } from '../../utils/format'

const route = useRoute()
const slug = computed(() => String(route.params.slug ?? ''))
const visitorStore = useVisitorStore()
const visitorId = visitorStore.ensure()

const liked = ref(false)
const likeCount = ref(0)
const likePending = ref(false)
const likeError = ref('')

const detailQuery = useQuery({
  queryKey: computed(() => ['public', 'product', slug.value]),
  queryFn: () => fetchProductDetail(slug.value, visitorId),
})
const releasesQuery = useQuery({
  queryKey: computed(() => ['public', 'product', slug.value, 'releases']),
  queryFn: () => fetchProductReleases(slug.value),
})

const product = computed(() => detailQuery.data.value?.data ?? null)
const releases = computed(() => releasesQuery.data.value?.data.items ?? [])
const errorMessage = computed(() =>
  getErrorMessage(detailQuery.error.value ?? releasesQuery.error.value),
)

watch(
  product,
  (current) => {
    if (!current) return
    liked.value = current.liked ?? false
    likeCount.value = current.like_count
  },
  { immediate: true },
)

let viewTimer: number | undefined

function scheduleViewReport(targetSlug: string): void {
  window.clearTimeout(viewTimer)
  const storageKey = `apphub_view_${targetSlug}`
  try {
    if (sessionStorage.getItem(storageKey)) return
  } catch {
    // Ignore storage failures; the server dedupes views per visitor per day.
  }
  viewTimer = window.setTimeout(() => {
    void reportProductView(targetSlug, visitorId)
      .then(() => {
        try {
          sessionStorage.setItem(storageKey, '1')
        } catch {
          // Ignore storage failures.
        }
      })
      .catch(() => {
        // Best-effort view reporting.
      })
  }, 3000)
}

watch(
  () => product.value?.slug,
  (nextSlug) => {
    if (nextSlug) scheduleViewReport(nextSlug)
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  window.clearTimeout(viewTimer)
})

async function toggleLike(): Promise<void> {
  if (likePending.value || !product.value) return
  const previousLiked = liked.value
  const previousCount = likeCount.value
  liked.value = !previousLiked
  likeCount.value = Math.max(0, previousCount + (liked.value ? 1 : -1))
  likePending.value = true
  likeError.value = ''
  try {
    const result = liked.value
      ? await likeProduct(slug.value, visitorId)
      : await unlikeProduct(slug.value, visitorId)
    liked.value = result.data.liked
    likeCount.value = result.data.like_count
  } catch (error: unknown) {
    liked.value = previousLiked
    likeCount.value = previousCount
    likeError.value = getErrorMessage(error)
  } finally {
    likePending.value = false
  }
}

const typeLabels: Record<string, string> = {
  firmware: '固件',
  image: '镜像',
  app: '手机 APP',
  pc: 'PC 程序',
  cli: 'CLI 程序',
}
</script>

<template>
  <div class="container detail-shell">
    <div v-if="detailQuery.isPending.value" class="empty-state">正在加载产品详情…</div>
    <div v-else-if="detailQuery.isError.value" class="empty-state">
      <strong>无法加载产品</strong>
      <span class="error-text">{{ errorMessage }}</span>
      <div style="margin-top: 16px">
        <RouterLink :to="{ name: 'products' }" class="btn">返回产品列表</RouterLink>
      </div>
    </div>

    <article v-else-if="product" class="detail-card">
      <div class="eyebrow">
        {{ typeLabels[product.type] ?? product.type }}
        <template v-if="product.latest_version"> · v{{ product.latest_version }}</template>
      </div>
      <h1>{{ product.name }}</h1>
      <p class="muted" style="font-size: 16px">{{ product.summary }}</p>

      <div class="detail-stats">
        <button
          type="button"
          class="like-button"
          :class="{ 'like-button--active': liked }"
          :disabled="likePending"
          :aria-pressed="liked"
          @click="toggleLike"
        >
          {{ liked ? '♥ 已赞' : '♡ 点赞' }} · {{ formatCount(likeCount) }}
        </button>
        <span>◉ {{ formatCount(product.view_count) }}</span>
        <span>↓ {{ formatCount(product.download_count) }}</span>
        <span v-if="product.published_at">发布于 {{ formatDate(product.published_at) }}</span>
      </div>
      <p v-if="likeError" class="error-text" style="margin: 6px 0 0">{{ likeError }}</p>

      <div v-if="product.tags.length" class="detail-tags">
        <span v-for="tag in product.tags" :key="tag" class="detail-tag">#{{ tag }}</span>
      </div>

      <div v-if="product.gallery.length" class="detail-gallery">
        <figure v-for="(item, index) in product.gallery" :key="`${item.url}-${index}`">
          <img
            v-if="item.kind === 'image'"
            :src="item.url"
            :alt="item.alt || product.name"
            loading="lazy"
          />
          <video
            v-else
            :src="item.url"
            :poster="item.poster_url ?? undefined"
            controls
            preload="metadata"
          />
        </figure>
      </div>

      <section class="detail-section">
        <h2>产品介绍</h2>
        <pre class="detail-description">{{ product.description_md || '暂无详细介绍' }}</pre>
      </section>

      <section class="detail-section">
        <h2>版本与下载</h2>
        <div v-if="releasesQuery.isPending.value" class="muted">正在加载版本…</div>
        <div v-else-if="!releases.length" class="empty-state">
          <strong>暂无可下载版本</strong>
          该产品尚未发布任何版本。
        </div>
        <div v-else class="release-list">
          <article v-for="release in releases" :key="release.id" class="release-item">
            <div class="release-item__head">
              <div>
                <strong>v{{ release.version }}</strong>
                <span v-if="release.title" class="muted"> · {{ release.title }}</span>
                <span class="muted" style="font-size: 12px">
                  · {{ release.platform }} / {{ release.arch }}
                </span>
              </div>
              <span class="eyebrow">{{ formatDate(release.published_at) }}</span>
            </div>
            <pre v-if="release.notes_md" class="release-notes">{{ release.notes_md }}</pre>
            <ul class="artifact-list">
              <li v-for="artifact in release.artifacts" :key="artifact.id">
                <span class="artifact-name">{{ artifact.name }}</span>
                <span class="muted">{{ formatBytes(artifact.size_bytes) }}</span>
                <a :href="artifact.download_url" class="btn btn--accent artifact-download">下载</a>
              </li>
            </ul>
          </article>
        </div>
      </section>
    </article>
  </div>
</template>

<style scoped>
.detail-stats {
  display: flex;
  gap: 12px;
  flex-wrap: wrap;
  align-items: center;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--color-ink-muted);
  margin-top: 16px;
}

.detail-stats > span {
  padding: 4px 10px;
  border-radius: 999px;
  border: 1px solid rgba(96, 165, 250, 0.16);
  background: rgba(8, 18, 42, 0.5);
}

.detail-tags {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  margin-top: 14px;
}

.detail-tag {
  font-family: var(--font-mono);
  font-size: 11px;
  padding: 3px 10px;
  border: 1px solid rgba(34, 211, 238, 0.24);
  border-radius: 999px;
  color: #8eedfa;
  background: rgba(34, 211, 238, 0.06);
}

.detail-gallery {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 12px;
  margin-top: 26px;
}

.detail-gallery figure {
  margin: 0;
  border: 1px solid rgba(96, 165, 250, 0.18);
  border-radius: var(--radius-md);
  overflow: hidden;
  background: #050d22;
  box-shadow: 0 12px 30px rgba(0, 0, 0, 0.35);
}

.detail-gallery img,
.detail-gallery video {
  width: 100%;
  aspect-ratio: 16 / 10;
  object-fit: cover;
}

.detail-section {
  margin-top: 34px;
  padding-top: 26px;
  border-top: 1px solid rgba(96, 165, 250, 0.14);
}

.detail-section h2 {
  font-family: var(--font-display);
  font-size: 22px;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: #eef7ff;
  margin: 0 0 14px;
}

.detail-description,
.release-notes {
  white-space: pre-wrap;
  word-break: break-word;
  font-family: var(--font-body);
  margin: 0;
  font-size: 14px;
  line-height: 1.8;
  color: #b9cce8;
}

.release-list {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.release-item {
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: var(--radius-md);
  padding: 18px;
  background: rgba(7, 16, 38, 0.56);
  backdrop-filter: blur(12px);
  transition: border-color var(--duration-fast) var(--ease-out), box-shadow var(--duration-normal) var(--ease-out);
}

.release-item:hover {
  border-color: rgba(34, 211, 238, 0.32);
  box-shadow: 0 12px 30px rgba(0, 0, 0, 0.3), 0 0 22px rgba(34, 211, 238, 0.08);
}

.release-item__head {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  align-items: baseline;
  color: #e9f5ff;
}

.release-notes {
  margin-top: 8px;
  color: var(--color-ink-muted);
}

.artifact-list {
  list-style: none;
  margin: 12px 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.artifact-list li {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  padding-top: 9px;
  border-top: 1px dashed rgba(96, 165, 250, 0.16);
}

.artifact-name {
  font-family: var(--font-mono);
  font-size: 13px;
  color: #cdefff;
  flex: 1;
  min-width: 160px;
}

.artifact-download {
  min-height: 32px;
  padding: 0 14px;
  font-size: 12px;
  border-radius: 9px;
}
</style>
