<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import ProductCard from '../../components/ProductCard.vue'
import SkeletonCard from '../../components/SkeletonCard.vue'
import { fetchHome, type HomeData } from '../../api/public'
import { getErrorMessage } from '../../api/http'
import { formatCount } from '../../utils/format'

const emptyHome: HomeData = { featured: [], latest: [], hot: [] }

const { data, isPending, isError, error, refetch } = useQuery({
  queryKey: ['public', 'home'],
  queryFn: fetchHome,
})

const home = computed<HomeData>(() => data.value?.data ?? emptyHome)
const errorMessage = computed(() => getErrorMessage(error.value))
const featuredProducts = computed(() => home.value.featured)
const latestProducts = computed(() => {
  const seen = new Set(featuredProducts.value.map((product) => product.id))
  const result = []
  for (const product of home.value.latest) {
    if (seen.has(product.id)) continue
    seen.add(product.id)
    result.push(product)
  }
  return result
})
const hotProducts = computed(() => {
  const seen = new Set(
    [...featuredProducts.value, ...latestProducts.value].map((product) => product.id),
  )
  const result = []
  for (const product of home.value.hot) {
    if (seen.has(product.id)) continue
    seen.add(product.id)
    result.push(product)
  }
  return result
})
const productCount = computed(
  () =>
    new Set(
      [...home.value.featured, ...home.value.latest, ...home.value.hot].map(
        (product) => product.id,
      ),
    ).size,
)

const chartHeights = [38, 56, 44, 72, 60, 88, 76, 52, 94, 68, 80, 58]
</script>

<template>
  <div class="home">
    <section class="hero" aria-labelledby="hero-heading">
      <div class="hero__ambient" aria-hidden="true">
        <div class="hero__grid"></div>
        <div class="hero__beam hero__beam--left"></div>
        <div class="hero__beam hero__beam--right"></div>
        <div class="hero__horizon"></div>
      </div>

      <div class="container hero__inner">
        <div class="hero__copy">
          <span class="hero__badge">
            <span class="hero__badge-dot" aria-hidden="true"></span>
            SOFTWARE ASSET HUB · OS / FIRMWARE / APP / CLI
          </span>
          <h1 id="hero-heading">
            每一次发布，<br />
            都成为<span class="gradient-text text-glow">可被发现的版本</span>。
          </h1>
          <p class="hero__lead">
            AppHub 以单一二进制统一管理固件、镜像、移动应用与桌面程序，
            内置心跳在线统计、灰度升级检查与开放 API Key，让 AI 助手与 CI 流水线直接上传草稿。
          </p>
          <div class="hero__actions">
            <RouterLink to="/products" class="btn btn--primary btn--lg">
              探索全部产品
              <span aria-hidden="true">→</span>
            </RouterLink>
            <RouterLink to="/tutorials" class="btn btn--ghost btn--lg">查看接入教程</RouterLink>
            <RouterLink to="/admin" class="btn btn--ghost btn--lg">进入管理后台</RouterLink>
          </div>
          <dl class="hero__metrics">
            <div class="hero__metric">
              <dt>展示作品</dt>
              <dd>{{ formatCount(productCount) }}</dd>
            </div>
            <div class="hero__metric">
              <dt>分发架构</dt>
              <dd>4+</dd>
            </div>
            <div class="hero__metric">
              <dt>开放协议</dt>
              <dd>Open API</dd>
            </div>
          </dl>
        </div>

        <div class="hero__scene" aria-hidden="true">
          <div class="hero__scene-note">界面示意 · 非实时数据</div>
          <div class="hero__scene-glow"></div>

          <svg class="hero__network" viewBox="0 0 640 640" fill="none">
            <defs>
              <linearGradient id="hero-line" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0%" stop-color="#22d3ee" stop-opacity="0.75" />
                <stop offset="100%" stop-color="#3b82f6" stop-opacity="0.08" />
              </linearGradient>
              <radialGradient id="hero-node" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stop-color="#a5f3fc" />
                <stop offset="55%" stop-color="#22d3ee" stop-opacity="0.7" />
                <stop offset="100%" stop-color="#22d3ee" stop-opacity="0" />
              </radialGradient>
            </defs>
            <g class="hero__network-lines" stroke="url(#hero-line)" stroke-width="1">
              <path d="M74 148 C 190 164, 238 232, 292 308" />
              <path d="M520 92 C 466 184, 430 224, 382 292" />
              <path d="M584 430 C 508 432, 458 400, 414 376" />
              <path d="M96 512 C 196 482, 238 430, 288 386" />
              <path d="M96 512 C 176 560, 304 566, 392 520" />
              <path d="M72 300 C 132 314, 168 320, 224 322" />
            </g>
            <g class="hero__network-pulses" fill="#67e8f9">
              <circle r="3" class="hero__pulse hero__pulse--1">
                <animateMotion dur="5s" repeatCount="indefinite" path="M74 148 C 190 164, 238 232, 292 308" />
              </circle>
              <circle r="3" class="hero__pulse hero__pulse--2">
                <animateMotion dur="6s" repeatCount="indefinite" path="M520 92 C 466 184, 430 224, 382 292" />
              </circle>
              <circle r="2.5" class="hero__pulse hero__pulse--3">
                <animateMotion dur="7s" repeatCount="indefinite" path="M584 430 C 508 432, 458 400, 414 376" />
              </circle>
            </g>
            <g>
              <circle cx="74" cy="148" r="12" fill="url(#hero-node)" />
              <circle cx="520" cy="92" r="10" fill="url(#hero-node)" />
              <circle cx="584" cy="430" r="13" fill="url(#hero-node)" />
              <circle cx="96" cy="512" r="11" fill="url(#hero-node)" />
              <circle cx="72" cy="300" r="7" fill="url(#hero-node)" />
              <circle cx="74" cy="148" r="2.5" fill="#e0fbff" />
              <circle cx="520" cy="92" r="2.2" fill="#e0fbff" />
              <circle cx="584" cy="430" r="2.8" fill="#e0fbff" />
              <circle cx="96" cy="512" r="2.4" fill="#e0fbff" />
              <circle cx="72" cy="300" r="1.8" fill="#e0fbff" />
            </g>
          </svg>

          <div class="phone">
            <div class="phone__frame">
              <div class="phone__notch"></div>
              <div class="phone__screen">
                <div class="phone__status">
                  <span>09:41</span>
                  <span class="phone__status-pill">5G</span>
                </div>
                <div class="phone__top">
                  <div>
                    <div class="phone__eyebrow">ASSET OVERVIEW</div>
                    <div class="phone__title">资产总览</div>
                  </div>
                  <span class="phone__live"><i></i>DEMO</span>
                </div>

                <div class="phone__gauge-row">
                  <div class="phone__gauge">
                    <div class="phone__gauge-core">
                      <strong>98.6%</strong>
                      <span>健康度</span>
                    </div>
                  </div>
                  <div class="phone__gauge-meta">
                    <div><span>在线设备</span><strong>1,284</strong></div>
                    <div><span>今日分发</span><strong>8,732</strong></div>
                    <div><span>平均时延</span><strong>32ms</strong></div>
                  </div>
                </div>

                <div class="phone__chart">
                  <div class="phone__chart-head"><span>流量趋势</span><span>7D</span></div>
                  <div class="phone__bars">
                    <i
                      v-for="(height, index) in chartHeights"
                      :key="index"
                      :style="{ height: `${height}%` }"
                    ></i>
                  </div>
                </div>

                <div class="phone__list">
                  <div class="phone__item">
                    <span class="phone__item-icon phone__item-icon--a">FW</span>
                    <div><strong>Edge 固件</strong><span>v2.4.0 · arm64</span></div>
                    <em class="phone__item-dot"></em>
                  </div>
                  <div class="phone__item">
                    <span class="phone__item-icon phone__item-icon--b">AP</span>
                    <div><strong>移动端 APP</strong><span>v5.1.2 · 灰度 25%</span></div>
                    <em class="phone__item-dot"></em>
                  </div>
                  <div class="phone__item">
                    <span class="phone__item-icon phone__item-icon--c">CL</span>
                    <div><strong>CLI 工具链</strong><span>v1.8.0 · 已签名</span></div>
                    <em class="phone__item-dot phone__item-dot--cyan"></em>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <div class="float-card float-card--online">
            <span class="float-card__icon">
              <svg viewBox="0 0 20 20" fill="none">
                <path
                  d="M3 15.5h14M5.5 12V8.5M10 12V4.5M14.5 12V6.5"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                />
              </svg>
            </span>
            <div><span>在线设备（示意）</span><strong>1,284</strong></div>
          </div>

          <div class="float-card float-card--release">
            <span class="float-card__icon float-card__icon--violet">
              <svg viewBox="0 0 20 20" fill="none">
                <path
                  d="M10 3v9m0 0 3.2-3.2M10 12 6.8 8.8M4 16h12"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </svg>
            </span>
            <div><span>最新发布</span><strong>v2.4.0</strong></div>
          </div>

          <div class="float-card float-card--secure">
            <span class="float-card__icon float-card__icon--green">
              <svg viewBox="0 0 20 20" fill="none">
                <path
                  d="m5 10.5 3.2 3L15 7"
                  stroke="currentColor"
                  stroke-width="1.8"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </svg>
            </span>
            <div><span>SHA-256 校验</span><strong>通过</strong></div>
          </div>

          <span class="data-node data-node--1"></span>
          <span class="data-node data-node--2"></span>
          <span class="data-node data-node--3"></span>
          <span class="data-node data-node--4"></span>
        </div>
      </div>

      <div class="hero__fade" aria-hidden="true"></div>
    </section>

    <section class="capabilities" aria-label="平台能力">
      <div class="container capabilities__grid">
        <article class="capability">
          <span class="capability__icon">
            <svg viewBox="0 0 24 24" fill="none">
              <path
                d="M12 3 20 7.5v9L12 21l-8-4.5v-9L12 3Z"
                stroke="currentColor"
                stroke-width="1.5"
              />
              <path d="M4.4 7.7 12 12l7.6-4.3M12 12v8.6" stroke="currentColor" stroke-width="1.5" />
            </svg>
          </span>
          <div>
            <h3>统一资产库</h3>
            <p>固件、镜像、APP、PC 与 CLI 共享一套版本、频道与制品模型。</p>
          </div>
        </article>
        <article class="capability">
          <span class="capability__icon capability__icon--violet">
            <svg viewBox="0 0 24 24" fill="none">
              <path
                d="M12 4v10m0 0 4-4m-4 4-4-4M4 20h16"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </span>
          <div>
            <h3>分片断点续传</h3>
            <p>浏览器分片上传、SHA-256 校验与原子移动，大文件分发稳定可靠。</p>
          </div>
        </article>
        <article class="capability">
          <span class="capability__icon capability__icon--blue">
            <svg viewBox="0 0 24 24" fill="none">
              <path
                d="M3 12h4l2.5-6 5 12L17 12h4"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </span>
          <div>
            <h3>心跳与灰度升级</h3>
            <p>设备在线统计、百分比灰度分桶、强制升级与最低支持版本策略。</p>
          </div>
        </article>
        <article class="capability">
          <span class="capability__icon capability__icon--green">
            <svg viewBox="0 0 24 24" fill="none">
              <path
                d="m8 8-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </span>
          <div>
            <h3>AI / CI 开放接口</h3>
            <p>API Key 作用域隔离、幂等写入与审计留痕，草稿由人工确认后发布。</p>
          </div>
        </article>
      </div>
    </section>

    <div class="container home__body">
      <template v-if="isPending">
        <section class="section" aria-busy="true" aria-label="正在加载作品">
          <div class="section__head">
            <div>
              <div class="eyebrow">01 — Featured</div>
              <h2>优秀作品</h2>
            </div>
          </div>
          <div class="product-grid product-grid--featured">
            <SkeletonCard v-for="n in 3" :key="n" />
          </div>
        </section>
        <div class="home-columns">
          <section class="section">
            <div class="section__head">
              <div>
                <div class="eyebrow">02 — Latest</div>
                <h2>最新作品</h2>
              </div>
            </div>
            <div class="product-grid">
              <SkeletonCard v-for="n in 2" :key="n" />
            </div>
          </section>
          <section class="section">
            <div class="section__head">
              <div>
                <div class="eyebrow">03 — Trending</div>
                <h2>最火作品</h2>
              </div>
            </div>
            <div class="hot-list">
              <div v-for="n in 4" :key="n" class="skeleton-hot-row">
                <span class="skeleton-line skeleton-line--xs"></span>
                <span class="skeleton-line"></span>
              </div>
            </div>
          </section>
        </div>
      </template>
      <div v-else-if="isError" class="empty-state">
        <strong>加载失败</strong>
        <span class="error-text">{{ errorMessage }}</span>
        <div class="empty-state__actions">
          <button class="btn" type="button" @click="refetch()">重新加载</button>
        </div>
      </div>

      <template v-else>
        <section class="section" aria-labelledby="featured-heading">
          <div class="section__head">
            <div>
              <div class="eyebrow">01 — Featured</div>
              <h2 id="featured-heading">优秀作品</h2>
            </div>
            <RouterLink to="/products" class="section__link">全部产品 →</RouterLink>
          </div>
          <div v-if="featuredProducts.length" class="product-grid product-grid--featured">
            <ProductCard
              v-for="product in featuredProducts"
              :key="product.id"
              :product="product"
              featured
            />
          </div>
          <div v-else class="empty-state">
            <strong>暂无精选作品</strong>
            管理员可在后台将产品标记为“优秀作品”并调整排序。
          </div>
        </section>

        <div class="home-columns">
          <section class="section" aria-labelledby="latest-heading">
            <div class="section__head">
              <div>
                <div class="eyebrow">02 — Latest</div>
                <h2 id="latest-heading">最新作品</h2>
              </div>
            </div>
            <div v-if="latestProducts.length" class="product-grid">
              <ProductCard
                v-for="product in latestProducts"
                :key="product.id"
                :product="product"
              />
            </div>
            <div v-else class="empty-state">
              <strong>暂无更多最新作品</strong>
              {{ home.latest.length ? '最新作品已在上方精选区域展示。' : '发布第一个产品后，这里会按发布时间倒序展示。' }}
            </div>
          </section>

          <section class="section" aria-labelledby="hot-heading">
            <div class="section__head">
              <div>
                <div class="eyebrow">03 — Trending</div>
                <h2 id="hot-heading">最火作品</h2>
              </div>
            </div>
            <div v-if="hotProducts.length" class="hot-list">
              <RouterLink
                v-for="(product, index) in hotProducts"
                :key="product.id"
                :to="{ name: 'product-detail', params: { slug: product.slug } }"
                class="hot-item"
              >
                <span class="hot-item__rank">{{ String(index + 1).padStart(2, '0') }}</span>
                <span class="hot-item__name">{{ product.name }}</span>
                <span class="hot-item__meta">
                  ♥ {{ formatCount(product.like_count) }} · ◉ {{ formatCount(product.view_count) }}
                </span>
              </RouterLink>
            </div>
            <div v-else class="empty-state">
              <strong>暂无更多热度作品</strong>
              {{
                home.hot.length
                  ? '当前热门作品已在前述榜单展示，发布更多产品后会在此补充。'
                  : '热度由点赞、浏览与下载加权并按时间衰减计算。'
              }}
            </div>
          </section>
        </div>
      </template>
    </div>
  </div>
</template>
