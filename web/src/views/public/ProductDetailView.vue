<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import ProductCard from '../../components/ProductCard.vue'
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
import { renderMarkdown } from '../../utils/markdown'

const route = useRoute()
const slug = computed(() => String(route.params.slug ?? ''))
const visitorStore = useVisitorStore()
const visitorId = visitorStore.ensure()

const liked = ref(false)
const likeCount = ref(0)
const likePending = ref(false)
const likeError = ref('')
const previewImage = ref<{ url: string; alt: string } | null>(null)
const copiedArtifactId = ref<string | null>(null)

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

const hasHeroMedia = computed(() => Boolean(product.value?.video_url || product.value?.cover_url))
const supportPlatforms = computed(() => {
  const targets = new Set<string>()
  for (const item of product.value?.releases_summary ?? []) {
    targets.add(`${item.platform} / ${item.arch}`)
  }
  return [...targets].slice(0, 4)
})

function setMetaDescription(content: string): void {
  let meta = document.querySelector('meta[name="description"]')
  if (!meta) {
    meta = document.createElement('meta')
    meta.setAttribute('name', 'description')
    document.head.appendChild(meta)
  }
  meta.setAttribute('content', content)
}

watch(
  product,
  (current) => {
    if (!current) return
    liked.value = current.liked ?? false
    likeCount.value = current.like_count
    document.title = `${current.name} · AppHub`
    setMetaDescription(
      current.summary || `${current.name} — AppHub 软件资产与版本分发平台`,
    )
  },
  { immediate: true },
)

let viewTimer: number | undefined
let copyTimer: number | undefined

function closePreview(): void {
  previewImage.value = null
}

function handlePreviewKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && previewImage.value) closePreview()
}

onMounted(() => {
  window.addEventListener('keydown', handlePreviewKeydown)
})

async function copyArtifactHash(artifactId: string, hash: string): Promise<void> {
  if (!hash || typeof navigator === 'undefined' || !navigator.clipboard) return
  try {
    await navigator.clipboard.writeText(hash)
    copiedArtifactId.value = artifactId
    window.clearTimeout(copyTimer)
    copyTimer = window.setTimeout(() => {
      copiedArtifactId.value = null
    }, 1600)
  } catch {
    // Clipboard access may be denied; keep the UI unchanged.
  }
}

const artifactKindLabels: Record<string, string> = {
  installer: '安装包',
  firmware: '固件',
  image: '镜像',
  archive: '压缩包',
  checksum: '校验文件',
  signature: '签名文件',
  other: '其他',
}

function artifactKindLabel(kind: string): string {
  return artifactKindLabels[kind] ?? kind
}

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
  window.clearTimeout(copyTimer)
  window.removeEventListener('keydown', handlePreviewKeydown)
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

function retryLoad(): void {
  void detailQuery.refetch()
  void releasesQuery.refetch()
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
    <div
      v-if="detailQuery.isPending.value"
      class="detail-skeleton"
      aria-busy="true"
      aria-label="正在加载产品详情"
    >
      <span class="skeleton-line skeleton-line--sm"></span>
      <div class="detail-skeleton__hero">
        <div class="detail-skeleton__copy">
          <span class="skeleton-line skeleton-line--xs"></span>
          <span class="skeleton-line skeleton-line--title"></span>
          <span class="skeleton-line"></span>
          <span class="skeleton-line skeleton-line--short"></span>
          <span class="skeleton-line skeleton-line--xs"></span>
        </div>
        <div class="skeleton-block detail-skeleton__media"></div>
      </div>
      <div class="skeleton-block detail-skeleton__panel"></div>
    </div>

    <div v-else-if="detailQuery.isError.value" class="empty-state">
      <strong>无法加载产品</strong>
      <span class="error-text">{{ errorMessage }}</span>
      <div class="empty-state__actions">
        <button class="btn btn--primary" type="button" @click="retryLoad">重新加载</button>
        <RouterLink :to="{ name: 'products' }" class="btn">返回产品列表</RouterLink>
      </div>
    </div>

    <article v-else-if="product" class="detail-card">
      <RouterLink :to="{ name: 'products' }" class="detail-back">← 返回产品列表</RouterLink>

      <header class="detail-hero" :class="{ 'detail-hero--with-media': hasHeroMedia }">
        <div class="detail-hero__copy">
          <div class="detail-eyebrow-row">
            <span class="detail-type-pill">{{ typeLabels[product.type] ?? product.type }}</span>
            <span v-if="product.latest_version" class="detail-version-pill">
              LATEST · v{{ product.latest_version }}
            </span>
            <span v-if="product.category" class="detail-category-pill">
              {{ product.category.name }}
            </span>
          </div>

          <h1>{{ product.name }}</h1>
          <p class="detail-summary">{{ product.summary }}</p>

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
            <span class="detail-stat">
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
            <span class="detail-stat">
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
            <span v-if="product.published_at" class="detail-stat detail-stat--date">
              发布于 {{ formatDate(product.published_at) }}
            </span>
          </div>
          <p v-if="likeError" class="error-text" style="margin: 8px 0 0">{{ likeError }}</p>

          <div v-if="product.tags.length" class="detail-tags">
            <span v-for="tag in product.tags" :key="tag" class="detail-tag">#{{ tag }}</span>
          </div>

          <div v-if="supportPlatforms.length" class="detail-support">
            <span class="detail-support__label">支持平台</span>
            <span v-for="target in supportPlatforms" :key="target" class="detail-support__chip">
              {{ target }}
            </span>
          </div>
        </div>

        <figure v-if="hasHeroMedia" class="detail-hero__media">
          <video
            v-if="product.video_url"
            :src="product.video_url"
            :poster="product.video_poster_url ?? product.cover_url ?? undefined"
            controls
            playsinline
            preload="metadata"
          ></video>
          <img v-else-if="product.cover_url" :src="product.cover_url" :alt="`${product.name} 封面`" />
          <figcaption>
            <span>LATEST RELEASE</span>
            <strong>{{ product.latest_version ? `v${product.latest_version}` : 'PREVIEW' }}</strong>
          </figcaption>
        </figure>
      </header>

      <div v-if="product.gallery.length" class="detail-gallery">
        <figure v-for="(item, index) in product.gallery" :key="`${item.url}-${index}`">
          <button
            v-if="item.kind === 'image'"
            type="button"
            class="gallery-preview-btn"
            :aria-label="`查看大图：${item.alt || product.name}`"
            @click="previewImage = { url: item.url, alt: item.alt || product.name }"
          >
            <img :src="item.url" :alt="item.alt || product.name" loading="lazy" />
          </button>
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
        <div class="detail-section__head">
          <div>
            <div class="eyebrow">01 — About</div>
            <h2>产品介绍</h2>
          </div>
        </div>
        <div
          class="detail-prose markdown-body"
          v-html="renderMarkdown(product.description_md || '暂无详细介绍')"
        ></div>
      </section>

      <section v-if="product.related_products.length" class="detail-section">
        <div class="detail-section__head">
          <div>
            <div class="eyebrow">02 — Related</div>
            <h2>关联产品</h2>
          </div>
          <span class="detail-section__count">{{ product.related_products.length }} 个关联</span>
        </div>
        <div class="related-grid">
          <ProductCard
            v-for="related in product.related_products"
            :key="related.id"
            :product="related"
          />
        </div>
      </section>

      <section class="detail-section">
        <div class="detail-section__head">
          <div>
            <div class="eyebrow">
              {{ product.related_products.length ? '03' : '02' }} — Releases
            </div>
            <h2>版本与下载</h2>
          </div>
          <div v-if="releases.length" class="detail-section__meta">
            <span class="detail-section__hint">最新 = 默认通道最新已发布版本</span>
            <span class="detail-section__count">{{ releases.length }} 个版本</span>
          </div>
        </div>

        <div v-if="releasesQuery.isPending.value" class="release-skeleton" aria-busy="true">
          <div v-for="n in 2" :key="n" class="skeleton-block release-skeleton__row"></div>
        </div>
        <div v-else-if="!releases.length" class="empty-state">
          <strong>暂无可下载版本</strong>
          该产品尚未发布任何版本。
        </div>
        <div v-else class="release-list">
          <article v-for="release in releases" :key="release.id" class="release-item">
            <div class="release-item__head">
              <div class="release-item__title">
                <span class="release-item__version">v{{ release.version }}</span>
                <span
                  v-if="product.latest_version && release.version === product.latest_version"
                  class="release-latest"
                >
                  最新
                </span>
                <span class="release-pill release-pill--channel">{{ release.channel }}</span>
                <span v-if="release.title" class="release-item__name">{{ release.title }}</span>
              </div>
              <div class="release-item__meta">
                <span class="release-pill">{{ release.platform }}</span>
                <span class="release-pill">{{ release.arch }}</span>
                <span class="eyebrow">{{ formatDate(release.published_at) }}</span>
              </div>
            </div>

            <div
              v-if="release.mandatory || release.rollout_percent < 100 || release.min_supported_version"
              class="release-flags"
            >
              <span v-if="release.mandatory" class="release-flag release-flag--warn">强制升级</span>
              <span v-if="release.min_supported_version" class="release-flag">
                最低支持 v{{ release.min_supported_version }}
              </span>
              <span v-if="release.rollout_percent < 100" class="release-flag">
                灰度 {{ release.rollout_percent }}%
              </span>
            </div>

            <div
              v-if="release.notes_md"
              class="release-notes markdown-body"
              v-html="renderMarkdown(release.notes_md)"
            ></div>
            <ul class="artifact-list">
              <li v-for="artifact in release.artifacts" :key="artifact.id">
                <span class="artifact-icon" aria-hidden="true">
                  <svg viewBox="0 0 20 20" fill="none">
                    <path
                      d="M10 2.8 16.2 6.2v7.6L10 17.2 3.8 13.8V6.2L10 2.8Z"
                      stroke="currentColor"
                      stroke-width="1.3"
                    />
                    <path d="M3.9 6.3 10 9.7l6.1-3.4M10 9.7v7.3" stroke="currentColor" stroke-width="1.3" />
                  </svg>
                </span>
                <div class="artifact-info">
                  <span class="artifact-name">
                    {{ artifact.name }}
                    <span class="artifact-kind">{{ artifactKindLabel(artifact.kind) }}</span>
                    <span v-if="artifact.is_external" class="artifact-badge">外链</span>
                  </span>
                  <span class="artifact-meta">
                    <template v-if="artifact.is_external">
                      {{ artifact.size_bytes > 0 ? formatBytes(artifact.size_bytes) : '外部链接' }}
                    </template>
                    <template v-else>{{ formatBytes(artifact.size_bytes) }}</template>
                    · SHA-256
                    <span class="artifact-hash">
                      {{ artifact.sha256 ? `${artifact.sha256.slice(0, 10)}…` : '未提供' }}
                      <button
                        v-if="artifact.sha256"
                        type="button"
                        class="artifact-copy"
                        :title="artifact.sha256"
                        @click="copyArtifactHash(artifact.id, artifact.sha256)"
                      >
                        {{ copiedArtifactId === artifact.id ? '已复制' : '复制' }}
                      </button>
                    </span>
                  </span>
                </div>
                <span v-if="!artifact.is_external" class="artifact-count">
                  ↓ {{ formatCount(artifact.download_count) }}
                </span>
                <a
                  :href="artifact.download_url"
                  :target="artifact.is_external ? '_blank' : undefined"
                  :rel="artifact.is_external ? 'noopener noreferrer' : undefined"
                  class="btn btn--accent artifact-download"
                >
                  下载
                </a>
              </li>
            </ul>
          </article>
        </div>
      </section>
    </article>

    <div
      v-if="previewImage"
      class="media-lightbox"
      role="dialog"
      aria-modal="true"
      aria-label="图片预览"
      @click.self="closePreview"
    >
      <button
        type="button"
        class="media-lightbox__close"
        aria-label="关闭预览"
        @click="closePreview"
      >
        ✕
      </button>
      <img :src="previewImage.url" :alt="previewImage.alt" class="media-lightbox__image" />
    </div>
  </div>
</template>

<style scoped>
.detail-skeleton {
  display: flex;
  flex-direction: column;
  gap: 20px;
  padding: 28px 0;
}

.detail-skeleton__hero {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 320px;
  gap: 32px;
  align-items: center;
}

.detail-skeleton__copy {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.detail-skeleton__media {
  aspect-ratio: 16 / 10;
  border-radius: var(--radius-md);
}

.detail-skeleton__panel {
  height: 180px;
  border-radius: var(--radius-md);
}

.detail-back {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--color-ink-muted);
  margin-bottom: 22px;
  transition: color var(--duration-fast) var(--ease-out);
}

.detail-back:hover {
  color: var(--color-accent);
}

.detail-hero {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: clamp(20px, 3vw, 36px);
  align-items: center;
}

.detail-hero--with-media {
  grid-template-columns: minmax(0, 1.15fr) minmax(0, 0.85fr);
}

.detail-eyebrow-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-bottom: 14px;
}

.detail-type-pill,
.detail-version-pill,
.detail-category-pill {
  display: inline-flex;
  align-items: center;
  padding: 4px 11px;
  border-radius: 999px;
  font-family: var(--font-mono);
  font-size: 10px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
}

.detail-type-pill {
  color: #02131f;
  font-weight: 700;
  background: linear-gradient(120deg, #67e8f9, #3b82f6);
  box-shadow: 0 0 18px rgba(34, 211, 238, 0.28);
}

.detail-version-pill {
  color: #8eedfa;
  border: 1px solid rgba(34, 211, 238, 0.3);
  background: rgba(34, 211, 238, 0.08);
}

.detail-category-pill {
  color: #c4b5fd;
  border: 1px solid rgba(139, 92, 246, 0.3);
  background: rgba(139, 92, 246, 0.1);
}

.detail-summary {
  margin: 0;
  font-size: 15px;
  line-height: 1.85;
  color: #adc2e2;
  max-width: 58ch;
}

.detail-hero__media {
  position: relative;
  margin: 0;
  aspect-ratio: 16 / 10;
  border-radius: var(--radius-md);
  overflow: hidden;
  border: 1px solid rgba(103, 232, 249, 0.26);
  background: #050d22;
  box-shadow: 0 24px 54px rgba(0, 0, 0, 0.42), 0 0 34px rgba(34, 211, 238, 0.12);
}

.detail-hero__media img,
.detail-hero__media video {
  width: 100%;
  height: 100%;
  object-fit: cover;
  transition: transform var(--duration-slow) var(--ease-out);
  background: #050d22;
}

.detail-hero__media img:hover {
  transform: scale(1.03);
}

.detail-hero__media figcaption {
  position: absolute;
  left: 12px;
  right: 12px;
  bottom: 12px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 12px;
  border-radius: 12px;
  border: 1px solid rgba(103, 232, 249, 0.22);
  background: rgba(4, 11, 28, 0.74);
  backdrop-filter: blur(14px);
  font-family: var(--font-mono);
  font-size: 10px;
  letter-spacing: 0.12em;
  color: #8ba2c7;
}

.detail-hero__media figcaption strong {
  color: #9ff3fc;
  font-size: 12px;
}

.detail-stats {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
  align-items: center;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--color-ink-muted);
  margin-top: 18px;
}

.detail-stat {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 11px;
  border-radius: 999px;
  border: 1px solid rgba(96, 165, 250, 0.16);
  background: rgba(8, 18, 42, 0.5);
}

.detail-stat svg {
  width: 13px;
  height: 13px;
  opacity: 0.85;
}

.detail-stat--date {
  border-style: dashed;
  background: transparent;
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

.detail-support {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 14px;
}

.detail-support__label {
  font-family: var(--font-mono);
  font-size: 10px;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: var(--color-ink-faint);
}

.detail-support__chip {
  padding: 3px 9px;
  border-radius: 7px;
  border: 1px solid rgba(96, 165, 250, 0.2);
  background: rgba(11, 24, 54, 0.56);
  font-family: var(--font-mono);
  font-size: 10px;
  color: #a8c4ea;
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

.gallery-preview-btn {
  display: block;
  width: 100%;
  padding: 0;
  border: none;
  background: none;
  cursor: zoom-in;
}

.gallery-preview-btn img {
  transition: transform var(--duration-normal) var(--ease-out);
}

.gallery-preview-btn:hover img {
  transform: scale(1.025);
}

.media-lightbox {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 32px;
  background: rgba(2, 6, 18, 0.86);
  backdrop-filter: blur(10px);
  animation: lightbox-in 0.18s var(--ease-out) both;
}

.media-lightbox__image {
  max-width: min(1200px, 92vw);
  max-height: 88vh;
  width: auto;
  height: auto;
  border-radius: 16px;
  border: 1px solid rgba(103, 232, 249, 0.24);
  box-shadow: 0 30px 90px rgba(0, 0, 0, 0.65), 0 0 48px rgba(34, 211, 238, 0.12);
  object-fit: contain;
}

.media-lightbox__close {
  position: absolute;
  top: 22px;
  right: 24px;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  border: 1px solid rgba(103, 232, 249, 0.28);
  background: rgba(8, 18, 42, 0.82);
  color: #d6f6ff;
  font-size: 15px;
  cursor: pointer;
  transition: border-color var(--duration-fast) var(--ease-out), background var(--duration-fast) var(--ease-out);
}

.media-lightbox__close:hover {
  border-color: rgba(34, 211, 238, 0.62);
  background: rgba(14, 30, 66, 0.9);
}

@keyframes lightbox-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

.detail-section {
  margin-top: 36px;
  padding-top: 28px;
  border-top: 1px solid rgba(96, 165, 250, 0.14);
}

.detail-section__head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
}

.detail-section h2 {
  font-family: var(--font-display);
  font-size: 23px;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: #eef7ff;
  margin: 5px 0 0;
}

.detail-section__count {
  padding: 4px 11px;
  border-radius: 999px;
  border: 1px solid rgba(96, 165, 250, 0.2);
  font-family: var(--font-mono);
  font-size: 11px;
  color: #9db8dd;
  background: rgba(8, 18, 42, 0.55);
}

.detail-section__meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.detail-section__hint {
  font-family: var(--font-mono);
  font-size: 10px;
  color: var(--color-ink-faint);
}

.release-pill--channel {
  border-color: rgba(139, 92, 246, 0.32);
  background: rgba(139, 92, 246, 0.1);
  color: #c4b5fd;
}

.detail-prose {
  padding: 20px 22px;
  border-radius: var(--radius-md);
  border: 1px solid rgba(96, 165, 250, 0.14);
  background: rgba(6, 14, 34, 0.46);
}

.related-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 16px;
}

.release-notes {
  margin-top: 10px;
  color: var(--color-ink-muted);
}

.release-notes.markdown-body p:last-child,
.release-notes.markdown-body ul:last-child,
.release-notes.markdown-body ol:last-child,
.release-notes.markdown-body pre:last-child {
  margin-bottom: 0;
}

.release-skeleton {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.release-skeleton__row {
  height: 116px;
  border-radius: var(--radius-md);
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
  align-items: center;
  color: #e9f5ff;
}

.release-item__title {
  display: flex;
  align-items: baseline;
  gap: 10px;
  flex-wrap: wrap;
}

.release-item__version {
  font-family: var(--font-mono);
  font-size: 16px;
  font-weight: 700;
  color: #9ff3fc;
  text-shadow: 0 0 18px rgba(34, 211, 238, 0.35);
}

.release-latest {
  padding: 2px 7px;
  border-radius: 999px;
  border: 1px solid rgba(52, 211, 153, 0.32);
  background: rgba(52, 211, 153, 0.1);
  font-family: var(--font-mono);
  font-size: 9px;
  letter-spacing: 0.08em;
  color: #6ee7b7;
}

.release-item__name {
  font-size: 14px;
  font-weight: 600;
  color: #e4f1ff;
}

.release-item__meta {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
}

.release-pill {
  font-family: var(--font-mono);
  font-size: 10px;
  letter-spacing: 0.04em;
  padding: 3px 9px;
  border-radius: 999px;
  border: 1px solid rgba(96, 165, 250, 0.2);
  background: rgba(11, 24, 54, 0.6);
  color: #a8c4ea;
}

.release-flags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 10px;
}

.release-flag {
  font-family: var(--font-mono);
  font-size: 10px;
  padding: 2px 8px;
  border-radius: 6px;
  color: #9db8dd;
  border: 1px solid rgba(96, 165, 250, 0.18);
  background: rgba(96, 165, 250, 0.06);
}

.release-flag--warn {
  color: #fcd34d;
  border-color: rgba(251, 191, 36, 0.3);
  background: rgba(251, 191, 36, 0.08);
}

.release-notes {
  margin-top: 10px;
  color: var(--color-ink-muted);
}

.artifact-list {
  list-style: none;
  margin: 14px 0 0;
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
  padding: 10px 12px;
  border: 1px solid rgba(96, 165, 250, 0.12);
  border-radius: 12px;
  background: rgba(5, 12, 30, 0.5);
  transition: border-color var(--duration-fast) var(--ease-out), background var(--duration-fast) var(--ease-out);
}

.artifact-list li:hover {
  border-color: rgba(34, 211, 238, 0.3);
  background: rgba(8, 19, 44, 0.62);
}

.artifact-icon {
  width: 32px;
  height: 32px;
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: #22d3ee;
  background: rgba(34, 211, 238, 0.1);
  border: 1px solid rgba(34, 211, 238, 0.24);
  flex-shrink: 0;
}

.artifact-icon svg {
  width: 17px;
  height: 17px;
}

.artifact-info {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
  min-width: 160px;
}

.artifact-name {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  font-family: var(--font-mono);
  font-size: 13px;
  color: #cdefff;
  word-break: break-all;
}

.artifact-kind {
  padding: 1px 6px;
  border-radius: 5px;
  border: 1px solid rgba(96, 165, 250, 0.22);
  background: rgba(96, 165, 250, 0.08);
  color: #a8c4ea;
  font-family: var(--font-body);
  font-size: 10px;
  letter-spacing: 0.02em;
}

.artifact-badge {
  padding: 1px 6px;
  border-radius: 5px;
  border: 1px solid rgba(251, 191, 36, 0.3);
  background: rgba(251, 191, 36, 0.1);
  color: #fcd34d;
  font-size: 9px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}

.artifact-meta {
  font-family: var(--font-mono);
  font-size: 10px;
  color: #6d85aa;
}

.artifact-hash {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.artifact-copy {
  padding: 1px 7px;
  border-radius: 999px;
  border: 1px solid rgba(34, 211, 238, 0.22);
  background: rgba(34, 211, 238, 0.06);
  color: #8eedfa;
  font-family: var(--font-mono);
  font-size: 9px;
  cursor: pointer;
  transition: border-color var(--duration-fast) var(--ease-out), background var(--duration-fast) var(--ease-out);
}

.artifact-copy:hover {
  border-color: rgba(34, 211, 238, 0.52);
  background: rgba(34, 211, 238, 0.14);
}

.artifact-count {
  font-family: var(--font-mono);
  font-size: 11px;
  color: #7e99c0;
  white-space: nowrap;
}

.artifact-download {
  min-height: 32px;
  padding: 0 14px;
  font-size: 12px;
  border-radius: 9px;
}

@media (max-width: 860px) {
  .detail-hero--with-media,
  .detail-skeleton__hero {
    grid-template-columns: minmax(0, 1fr);
  }

  .detail-skeleton__media {
    display: none;
  }
}

@media (max-width: 640px) {
  .detail-shell {
    padding-top: var(--space-5);
  }

  .detail-prose {
    padding: 16px;
  }

  .release-item {
    padding: 14px;
  }

  .artifact-count {
    display: none;
  }
}
</style>
