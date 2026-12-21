import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router'
import { pinia } from '../stores'
import { useAuthStore } from '../stores/auth'

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    component: () => import('../layouts/PublicLayout.vue'),
    children: [
      {
        path: '',
        name: 'home',
        component: () => import('../views/public/HomeView.vue'),
        meta: { title: '首页' },
      },
      {
        path: 'products',
        name: 'products',
        component: () => import('../views/public/ProductListView.vue'),
        meta: { title: '产品列表' },
      },
      {
        path: 'products/:slug',
        name: 'product-detail',
        component: () => import('../views/public/ProductDetailView.vue'),
        meta: { title: '产品详情' },
      },
      {
        path: 'tutorials',
        name: 'tutorials',
        component: () => import('../views/public/TutorialHubView.vue'),
        meta: { title: '接入教程' },
      },
      {
        path: 'tutorials/ai-publish',
        name: 'tutorial-ai-publish',
        component: () => import('../views/public/TutorialAiPublishView.vue'),
        meta: { title: 'AI 助手发布教程' },
      },
      {
        path: 'tutorials/client-integration',
        name: 'tutorial-client-integration',
        component: () => import('../views/public/TutorialClientIntegrationView.vue'),
        meta: { title: '程序接入教程' },
      },
    ],
  },
  {
    path: '/admin/login',
    name: 'admin-login',
    component: () => import('../views/admin/LoginView.vue'),
    meta: { title: '管理员登录' },
  },
  {
    path: '/admin',
    component: () => import('../layouts/AdminLayout.vue'),
    meta: { requiresAuth: true },
    children: [
      {
        path: '',
        redirect: { name: 'admin-dashboard' },
      },
      {
        path: 'dashboard',
        name: 'admin-dashboard',
        component: () => import('../views/admin/DashboardView.vue'),
        meta: { title: '数据概览' },
      },
      {
        path: 'products',
        name: 'admin-products',
        component: () => import('../views/admin/ProductsView.vue'),
        meta: { title: '产品管理' },
      },
      {
        path: 'products/new',
        name: 'admin-product-new',
        component: () => import('../views/admin/ProductEditView.vue'),
        meta: { title: '新建产品' },
      },
      {
        path: 'products/:id/edit',
        name: 'admin-product-edit',
        component: () => import('../views/admin/ProductEditView.vue'),
        meta: { title: '编辑产品' },
      },
      {
        path: 'products/:id/releases',
        name: 'admin-product-releases',
        component: () => import('../views/admin/ReleasesView.vue'),
        meta: { title: '版本与发布' },
      },
      {
        path: 'products/:id/metrics',
        name: 'admin-product-metrics',
        component: () => import('../views/admin/MetricsView.vue'),
        meta: { title: '趋势指标' },
      },
      {
        path: 'products/:id/devices',
        name: 'admin-product-devices',
        component: () => import('../views/admin/DevicesView.vue'),
        meta: { title: '设备管理' },
      },
      {
        path: 'categories',
        name: 'admin-categories',
        component: () => import('../views/admin/CategoriesView.vue'),
        meta: { title: '产品分类' },
      },
      {
        path: 'ads',
        name: 'admin-ads',
        component: () => import('../views/admin/AdsView.vue'),
        meta: { title: '开屏广告' },
      },
      {
        path: 'notices',
        name: 'admin-notices',
        component: () => import('../views/admin/NoticesView.vue'),
        meta: { title: '安全通知' },
      },
      {
        path: 'api-keys',
        name: 'admin-api-keys',
        component: () => import('../views/admin/ApiKeysView.vue'),
        meta: { title: 'API 密钥' },
      },
      {
        path: 'audit',
        name: 'admin-audit',
        component: () => import('../views/admin/AuditView.vue'),
        meta: { title: '审计日志' },
      },
      {
        path: 'settings',
        name: 'admin-settings',
        component: () => import('../views/admin/SettingsView.vue'),
        meta: { title: '系统设置' },
      },
    ],
  },
  {
    path: '/:pathMatch(.*)*',
    name: 'not-found',
    component: () => import('../views/NotFoundView.vue'),
    meta: { title: '页面不存在' },
  },
]

const router = createRouter({
  history: createWebHistory(),
  routes,
  scrollBehavior() {
    return { top: 0 }
  },
})

router.beforeEach(async (to) => {
  if (to.matched.some((record) => record.meta.requiresAuth === true)) {
    const auth = useAuthStore(pinia)
    const authenticated = await auth.ensureSession()
    if (!authenticated) {
      return { name: 'admin-login', query: { redirect: to.fullPath } }
    }
  }
  return true
})

router.afterEach((to) => {
  const title = typeof to.meta.title === 'string' ? to.meta.title : ''
  document.title = title ? `${title} · AppHub` : 'AppHub'
  const description = document.querySelector('meta[name="description"]')
  if (description) {
    description.setAttribute(
      'content',
      to.name === 'product-detail'
        ? 'AppHub 软件资产与版本分发平台 — 查看产品详情、版本说明与制品下载'
        : 'AppHub — 固件、镜像、APP、PC 与 CLI 软件资产统一管理平台',
    )
  }
})

export default router
