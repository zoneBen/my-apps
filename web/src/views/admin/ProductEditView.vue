<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'
import {
  ElButton,
  ElForm,
  ElFormItem,
  ElInput,
  ElInputNumber,
  ElMessage,
  ElOption,
  ElSelect,
  ElSwitch,
  ElTag,
} from 'element-plus'
import ChannelsPanel from '../../components/ChannelsPanel.vue'
import FileUploader from '../../components/FileUploader.vue'
import {
  createProduct,
  getProduct,
  listCategories,
  listProducts,
  updateProduct,
  type AdminProductListItem,
  type Category,
  type FileDto,
  type MediaInput,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'

interface EditableMedia {
  file_id: string
  kind: 'image' | 'video'
  alt_text: string
  url: string
  poster_file_id: string | null
}

const route = useRoute()
const router = useRouter()
const productId = computed(() => (typeof route.params.id === 'string' ? route.params.id : ''))
const isNew = computed(() => !productId.value)

const loading = ref(false)
const saving = ref(false)
const errorText = ref('')
const categories = ref<Category[]>([])
const productOptions = ref<AdminProductListItem[]>([])
const status = ref('draft')
const coverUrl = ref<string | null>(null)
const mediaList = ref<EditableMedia[]>([])

const form = reactive({
  slug: '',
  name: '',
  type: 'firmware',
  category_id: '',
  summary: '',
  description_md: '',
  tagsText: '',
  featured: false,
  featured_rank: 0,
  cover_file_id: null as string | null,
  relatedProductIds: [] as string[],
})

const relatedCandidates = computed(() =>
  productOptions.value.filter((item) => item.id !== productId.value),
)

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

function resetForm(): void {
  form.slug = ''
  form.name = ''
  form.type = 'firmware'
  form.category_id = ''
  form.summary = ''
  form.description_md = ''
  form.tagsText = ''
  form.featured = false
  form.featured_rank = 0
  form.cover_file_id = null
  form.relatedProductIds = []
  coverUrl.value = null
  mediaList.value = []
  status.value = 'draft'
  errorText.value = ''
}

async function loadCategories(): Promise<void> {
  try {
    categories.value = await listCategories()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}

async function loadProductOptions(): Promise<void> {
  try {
    const result = await listProducts({ page: 1, page_size: 100 })
    productOptions.value = result.items
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}

async function loadProduct(): Promise<void> {
  if (!productId.value) {
    resetForm()
    return
  }
  loading.value = true
  errorText.value = ''
  try {
    const product = await getProduct(productId.value)
    form.slug = product.slug
    form.name = product.name
    form.type = product.type
    form.category_id = product.category_id ?? ''
    form.summary = product.summary
    form.description_md = product.description_md
    form.tagsText = product.tags.join(', ')
    form.featured = product.featured
    form.featured_rank = product.featured_rank
    form.cover_file_id = product.cover_file_id
    form.relatedProductIds = product.related_products.map((item) => item.id)
    coverUrl.value = product.cover_url
    status.value = product.status
    mediaList.value = product.media.map((item) => ({
      file_id: item.file_id,
      kind: item.kind,
      alt_text: item.alt_text,
      url: item.url,
      poster_file_id: item.poster_file_id,
    }))
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  await Promise.all([loadCategories(), loadProductOptions()])
  await loadProduct()
})

watch(productId, () => {
  void loadProductOptions()
  void loadProduct()
})

function parseTags(text: string): string[] {
  return text
    .split(/[,，\n]/)
    .map((tag) => tag.trim())
    .filter(Boolean)
}

function onCoverUploaded(file: FileDto): void {
  form.cover_file_id = file.id
  coverUrl.value = file.url
}

function clearCover(): void {
  form.cover_file_id = null
  coverUrl.value = null
}

function onGalleryUploaded(file: FileDto): void {
  mediaList.value = [
    ...mediaList.value,
    {
      file_id: file.id,
      kind: 'image',
      alt_text: '',
      url: file.url,
      poster_file_id: null,
    },
  ]
}

function removeMedia(index: number): void {
  mediaList.value = mediaList.value.filter((_, idx) => idx !== index)
}

async function save(): Promise<void> {
  if (!form.name.trim()) {
    ElMessage.warning('请输入产品名称')
    return
  }
  if (isNew.value && !form.slug.trim()) {
    ElMessage.warning('请输入产品 slug')
    return
  }
  saving.value = true
  errorText.value = ''
  try {
    const media: MediaInput[] = mediaList.value.map((item, index) => ({
      kind: item.kind,
      file_id: item.file_id,
      poster_file_id: item.poster_file_id,
      alt_text: item.alt_text,
      sort_order: index,
    }))
    const payload = {
      name: form.name.trim(),
      type: form.type,
      summary: form.summary,
      description_md: form.description_md,
      category_id: form.category_id || null,
      tags: parseTags(form.tagsText),
      featured: form.featured,
      featured_rank: form.featured_rank ?? 0,
      cover_file_id: form.cover_file_id,
      media,
      related_product_ids: [...form.relatedProductIds],
    }
    if (isNew.value) {
      const created = await createProduct({ ...payload, slug: form.slug.trim() })
      ElMessage.success('产品已创建')
      await router.replace({ name: 'admin-product-edit', params: { id: created.id } })
    } else {
      await updateProduct(productId.value, payload)
      ElMessage.success('产品已保存')
      await loadProduct()
    }
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
    ElMessage.error(errorText.value)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div v-loading="loading" class="edit-page">
    <div class="edit-header">
      <div>
        <RouterLink :to="{ name: 'admin-products' }" class="back-link">← 返回产品列表</RouterLink>
        <div class="edit-title-row">
          <h2>{{ isNew ? '新建产品' : form.name || '编辑产品' }}</h2>
          <ElTag v-if="!isNew" :type="statusTypes[status] ?? 'info'" size="small">
            {{ statusLabels[status] ?? status }}
          </ElTag>
        </div>
      </div>
      <div class="edit-actions">
        <RouterLink
          v-if="!isNew"
          :to="{ name: 'admin-product-releases', params: { id: productId } }"
        >
          <ElButton>版本与发布</ElButton>
        </RouterLink>
        <RouterLink
          v-if="!isNew"
          :to="{ name: 'admin-product-metrics', params: { id: productId } }"
        >
          <ElButton>趋势指标</ElButton>
        </RouterLink>
        <RouterLink
          v-if="!isNew"
          :to="{ name: 'admin-product-devices', params: { id: productId } }"
        >
          <ElButton>设备</ElButton>
        </RouterLink>
        <ElButton type="primary" :loading="saving" @click="save">
          {{ isNew ? '创建产品' : '保存修改' }}
        </ElButton>
      </div>
    </div>

    <div v-if="errorText" class="error-text" style="margin-bottom: 12px">{{ errorText }}</div>

    <div class="edit-grid">
      <div class="edit-main">
        <section class="panel-card">
          <h3>基础信息</h3>
          <ElForm label-position="top">
            <div class="form-grid">
              <ElFormItem label="产品名称" required>
                <ElInput v-model="form.name" maxlength="120" placeholder="如 演示固件" />
              </ElFormItem>
              <ElFormItem label="Slug" :required="isNew">
                <ElInput
                  v-model="form.slug"
                  :disabled="!isNew"
                  placeholder="小写字母、数字、连字符，如 fw-demo"
                />
              </ElFormItem>
              <ElFormItem label="类型" required>
                <ElSelect v-model="form.type" style="width: 100%">
                  <ElOption label="固件" value="firmware" />
                  <ElOption label="镜像" value="image" />
                  <ElOption label="手机 APP" value="app" />
                  <ElOption label="PC 程序" value="pc" />
                  <ElOption label="CLI 程序" value="cli" />
                </ElSelect>
              </ElFormItem>
              <ElFormItem>
                <template #label>
                  <div class="field-label">
                    <span>分类</span>
                    <RouterLink
                      :to="{ name: 'admin-categories' }"
                      target="_blank"
                      class="field-link"
                    >
                      管理分类 ↗
                    </RouterLink>
                  </div>
                </template>
                <ElSelect
                  v-model="form.category_id"
                  clearable
                  filterable
                  placeholder="未分类"
                  no-data-text="暂无分类，请先创建分类"
                  style="width: 100%"
                >
                  <ElOption
                    v-for="category in categories"
                    :key="category.id"
                    :label="`${category.name}（${category.slug}）`"
                    :value="category.id"
                  />
                </ElSelect>
              </ElFormItem>
            </div>
            <ElFormItem label="一句话简介">
              <ElInput v-model="form.summary" maxlength="300" show-word-limit placeholder="列表与卡片展示的简短介绍" />
            </ElFormItem>
            <ElFormItem label="详细介绍（Markdown）">
              <ElInput
                v-model="form.description_md"
                type="textarea"
                :rows="8"
                placeholder="支持 Markdown 语法"
              />
            </ElFormItem>
            <ElFormItem label="标签">
              <ElInput v-model="form.tagsText" placeholder="用逗号分隔，如 Linux, 工具" />
            </ElFormItem>
          </ElForm>
        </section>

        <section class="panel-card">
          <div class="panel-head">
            <div>
              <h3>关联产品</h3>
              <p class="muted panel-desc">
                可多选关联产品，例如固件关联镜像、镜像关联多个刷机工具；关联关系双向生效，并展示在公开详情页。
              </p>
            </div>
            <span v-if="form.relatedProductIds.length" class="related-count">
              已选 {{ form.relatedProductIds.length }} 个
            </span>
          </div>
          <ElSelect
            v-model="form.relatedProductIds"
            class="related-select"
            multiple
            filterable
            clearable
            collapse-tags
            collapse-tags-tooltip
            :max-collapse-tags="3"
            placeholder="选择关联产品（可多选）"
            no-data-text="暂无可关联的其他产品"
            style="width: 100%"
          >
            <ElOption
              v-for="item in relatedCandidates"
              :key="item.id"
              :label="`${item.name}（${typeLabels[item.type] ?? item.type}）`"
              :value="item.id"
            >
              <div class="related-option">
                <span>{{ item.name }}</span>
                <span class="related-option__meta">
                  {{ typeLabels[item.type] ?? item.type }} · {{ statusLabels[item.status] ?? item.status }}
                </span>
              </div>
            </ElOption>
          </ElSelect>
        </section>

        <section class="panel-card">
          <h3>封面与图库</h3>
          <div class="cover-row">
            <div class="cover-preview">
              <img v-if="coverUrl" :src="coverUrl" alt="封面预览" />
              <span v-else class="muted">暂无封面</span>
            </div>
            <div class="cover-actions">
              <FileUploader purpose="image" accept="image/*" label="上传封面" @uploaded="onCoverUploaded" />
              <ElButton v-if="form.cover_file_id" size="small" link type="danger" @click="clearCover">
                移除封面
              </ElButton>
              <p class="muted" style="font-size: 12px; margin: 4px 0 0">
                推荐 PNG / JPEG / WebP 位图；文件上传完成后会自动回填到表单。
              </p>
            </div>
          </div>

          <h4 style="margin: 20px 0 8px">图库</h4>
          <div v-if="mediaList.length" class="gallery-grid">
            <div v-for="(item, index) in mediaList" :key="`${item.file_id}-${index}`" class="gallery-item">
              <img :src="item.url" :alt="item.alt_text || '图库图片'" />
              <ElButton size="small" type="danger" link @click="removeMedia(index)">移除</ElButton>
            </div>
          </div>
          <p v-else class="muted" style="font-size: 13px">暂无图库图片</p>
          <div style="margin-top: 10px">
            <FileUploader purpose="image" accept="image/*" label="添加图库图片" @uploaded="onGalleryUploaded" />
          </div>
        </section>
      </div>

      <div class="edit-side">
        <section class="panel-card">
          <h3>展示设置</h3>
          <ElForm label-position="top">
            <ElFormItem label="设为优秀作品">
              <ElSwitch v-model="form.featured" />
            </ElFormItem>
            <ElFormItem label="精选排序（越小越靠前）">
              <ElInputNumber v-model="form.featured_rank" :step="1" />
            </ElFormItem>
          </ElForm>
          <ElButton type="primary" :loading="saving" style="width: 100%" @click="save">
            {{ isNew ? '创建产品' : '保存修改' }}
          </ElButton>
          <p v-if="!isNew" class="muted" style="font-size: 12px; margin: 10px 0 0">
            上架前至少需要上传封面或发布一个版本。
          </p>
        </section>

        <ChannelsPanel v-if="!isNew" :product-id="productId" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.edit-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.field-label {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
}

.field-link {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-accent);
  transition: color var(--duration-fast) var(--ease-out);
}

.field-link:hover {
  color: #a5f3fc;
}

.panel-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}

.panel-head h3 {
  margin: 0 0 4px;
}

.panel-desc {
  margin: 0;
  font-size: 12px;
  line-height: 1.7;
}

.related-count {
  flex-shrink: 0;
  padding: 3px 10px;
  border-radius: 999px;
  border: 1px solid rgba(34, 211, 238, 0.24);
  background: rgba(34, 211, 238, 0.08);
  font-family: var(--font-mono);
  font-size: 11px;
  color: #8eedfa;
  white-space: nowrap;
}

.related-option {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.related-option__meta {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--color-ink-muted);
}

.edit-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: var(--space-4);
  flex-wrap: wrap;
}

.back-link {
  font-size: 13px;
  color: var(--color-ink-muted);
}

.edit-title-row {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
}

.edit-title-row h2 {
  margin: 0;
  font-family: var(--font-display);
  font-size: 24px;
}

.edit-actions {
  display: flex;
  gap: 8px;
  align-items: center;
}

.edit-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr);
  gap: var(--space-4);
  align-items: start;
}

.edit-main,
.edit-side {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.panel-card {
  background: linear-gradient(158deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: var(--radius-md);
  padding: var(--space-5);
  backdrop-filter: blur(16px);
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.3);
}

.panel-card h3,
.panel-card h4 {
  margin: 0 0 12px;
  font-size: 16px;
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 16px;
}

.cover-row {
  display: flex;
  gap: 16px;
  align-items: flex-start;
  flex-wrap: wrap;
}

.cover-preview {
  width: 200px;
  aspect-ratio: 16 / 10;
  border: 1px dashed rgba(96, 165, 250, 0.32);
  border-radius: 12px;
  background: rgba(6, 14, 34, 0.62);
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  flex-shrink: 0;
}

.cover-preview img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.cover-actions {
  flex: 1;
  min-width: 220px;
}

.gallery-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 12px;
}

.gallery-item {
  border: 1px solid rgba(96, 165, 250, 0.18);
  border-radius: 12px;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  background: rgba(6, 14, 34, 0.42);
}

.gallery-item img {
  width: 100%;
  aspect-ratio: 16 / 10;
  object-fit: cover;
}

.gallery-item .el-button {
  margin: 4px 0;
}

@media (max-width: 960px) {
  .edit-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}

@media (max-width: 640px) {
  .form-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
