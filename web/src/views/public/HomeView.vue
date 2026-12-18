<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { useQuery } from '@tanstack/vue-query'
import ProductCard from '../../components/ProductCard.vue'
import { fetchHome, type HomeData } from '../../api/public'
import { getErrorMessage } from '../../api/http'
import { formatCount } from '../../utils/format'

const emptyHome: HomeData = { featured: [], latest: [], hot: [] }

const { data, isPending, isError, error } = useQuery({
  queryKey: ['public', 'home'],
  queryFn: fetchHome,
})

const home = computed<HomeData>(() => data.value?.data ?? emptyHome)
const errorMessage = computed(() => getErrorMessage(error.value))
const productCount = computed(
  () => home.value.featured.length + home.value.latest.length + home.value.hot.length,
)
</script>

<template>
  <div class="container">
    <section class="hero">
      <div>
        <div class="eyebrow">Software Asset Hub · 固件 / 镜像 / APP / PC / CLI</div>
        <h1>把每一次发布，<br />变成<em>可被发现的版本</em>。</h1>
        <p class="hero__lead">
          AppHub 统一管理软件资产、版本通道与分发制品，内置心跳与升级检查协议，
          并开放 API Key 让 AI 助手与 CI 直接上传草稿。
        </p>
        <div class="hero__actions">
          <RouterLink to="/products" class="btn btn--primary">浏览全部产品</RouterLink>
          <RouterLink to="/admin" class="btn">进入管理后台</RouterLink>
        </div>
      </div>

      <aside class="hero__panel" aria-label="平台概况">
        <div class="eyebrow">M0 骨架已运行</div>
        <p class="muted" style="margin: 12px 0 0; font-size: 14px">
          Rust + Axum 单二进制已内嵌本页面，SQLite/PostgreSQL 迁移与本地存储已就绪。
          产品发布后，三榜将自动填充。
        </p>
        <div class="hero__stats">
          <div class="hero__stat">
            <strong>{{ formatCount(productCount) }}</strong>
            <span>当前展示作品</span>
          </div>
          <div class="hero__stat">
            <strong>3</strong>
            <span>首页榜单</span>
          </div>
          <div class="hero__stat">
            <strong>1</strong>
            <span>后台角色</span>
          </div>
          <div class="hero__stat">
            <strong>∞</strong>
            <span>可上传版本</span>
          </div>
        </div>
      </aside>
    </section>

    <div v-if="isPending" class="empty-state">正在加载作品…</div>
    <div v-else-if="isError" class="empty-state">
      <strong>加载失败</strong>
      <span class="error-text">{{ errorMessage }}</span>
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
        <div v-if="home.featured.length" class="product-grid product-grid--featured">
          <ProductCard
            v-for="product in home.featured"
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
          <div v-if="home.latest.length" class="product-grid">
            <ProductCard v-for="product in home.latest" :key="product.id" :product="product" />
          </div>
          <div v-else class="empty-state">
            <strong>暂无最新作品</strong>
            发布第一个产品后，这里会按发布时间倒序展示。
          </div>
        </section>

        <section class="section" aria-labelledby="hot-heading">
          <div class="section__head">
            <div>
              <div class="eyebrow">03 — Trending</div>
              <h2 id="hot-heading">最火作品</h2>
            </div>
          </div>
          <div v-if="home.hot.length" class="hot-list">
            <RouterLink
              v-for="(product, index) in home.hot"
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
            <strong>暂无热度数据</strong>
            热度由点赞、浏览与下载加权并按时间衰减计算。
          </div>
        </section>
      </div>
    </template>
  </div>
</template>
