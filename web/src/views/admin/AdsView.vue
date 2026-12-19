<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import {
  ElButton,
  ElDialog,
  ElForm,
  ElFormItem,
  ElInput,
  ElInputNumber,
  ElMessage,
  ElMessageBox,
  ElOption,
  ElSelect,
  ElSwitch,
  ElTable,
  ElTableColumn,
  ElTag,
} from 'element-plus'
import FileUploader from '../../components/FileUploader.vue'
import {
  createAd,
  deleteAd,
  listAds,
  listChannels,
  listProducts,
  updateAd,
  type AdPayload,
  type AdminProductListItem,
  type Channel,
  type FileDto,
  type SplashAd,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { fromLocalDateTimeInput, toLocalDateTimeInput } from '../../utils/datetime'
import { formatDate } from '../../utils/format'

const ads = ref<SplashAd[]>([])
const products = ref<AdminProductListItem[]>([])
const channels = ref<Channel[]>([])
const loading = ref(false)
const saving = ref(false)
const errorText = ref('')
const dialogVisible = ref(false)
const editingId = ref<string | null>(null)

const form = reactive({
  name: '',
  product_id: '',
  platform: '',
  channel_id: '',
  min_version: '',
  max_version: '',
  media_type: 'image' as 'image' | 'video',
  media_file_id: '',
  media_preview_url: '',
  click_url: '',
  start_at: '',
  end_at: '',
  weight: 100,
  priority: 0,
  enabled: true,
})

function resetForm(): void {
  form.name = ''
  form.product_id = ''
  form.platform = ''
  form.channel_id = ''
  form.min_version = ''
  form.max_version = ''
  form.media_type = 'image'
  form.media_file_id = ''
  form.media_preview_url = ''
  form.click_url = ''
  form.start_at = ''
  form.end_at = ''
  form.weight = 100
  form.priority = 0
  form.enabled = true
}

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    const [adList, productResult] = await Promise.all([
      listAds(),
      listProducts({ page: 1, page_size: 100 }),
    ])
    ads.value = adList
    products.value = productResult.items
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

async function loadChannels(productId: string): Promise<void> {
  if (!productId) {
    channels.value = []
    return
  }
  try {
    channels.value = await listChannels(productId)
  } catch {
    channels.value = []
  }
}

watch(
  () => form.product_id,
  (productId) => {
    void loadChannels(productId).then(() => {
      if (form.channel_id && !channels.value.some((item) => item.id === form.channel_id)) {
        form.channel_id = ''
      }
    })
  },
)

onMounted(() => {
  void load()
})

function productName(id: string | null): string {
  if (!id) return '全部产品'
  return products.value.find((product) => product.id === id)?.name ?? id
}

function channelName(id: string | null): string {
  if (!id) return '全部通道'
  return channels.value.find((channel) => channel.id === id)?.name ?? id
}

function targetingSummary(ad: SplashAd): string {
  const parts = [productName(ad.product_id)]
  parts.push(ad.platform || '全平台')
  if (ad.channel_id) parts.push(channelName(ad.channel_id))
  if (ad.min_version || ad.max_version) {
    parts.push(`${ad.min_version || '…'} ~ ${ad.max_version || '…'}`)
  }
  return parts.join(' · ')
}

function openCreate(): void {
  editingId.value = null
  resetForm()
  dialogVisible.value = true
}

function openEdit(ad: SplashAd): void {
  editingId.value = ad.id
  resetForm()
  form.name = ad.name
  form.product_id = ad.product_id ?? ''
  form.platform = ad.platform ?? ''
  form.channel_id = ad.channel_id ?? ''
  form.min_version = ad.min_version ?? ''
  form.max_version = ad.max_version ?? ''
  form.media_type = ad.media_type
  form.media_file_id = ad.media_file_id
  form.media_preview_url = `/api/v1/admin/files/${ad.media_file_id}`
  form.click_url = ad.click_url ?? ''
  form.start_at = toLocalDateTimeInput(ad.start_at)
  form.end_at = toLocalDateTimeInput(ad.end_at)
  form.weight = ad.weight
  form.priority = ad.priority
  form.enabled = ad.enabled
  dialogVisible.value = true
}

function onMediaUploaded(file: FileDto): void {
  form.media_file_id = file.id
  form.media_preview_url = file.url
}

async function save(): Promise<void> {
  if (!form.name.trim()) {
    ElMessage.warning('请输入广告名称')
    return
  }
  if (!form.media_file_id) {
    ElMessage.warning('请上传广告媒体文件')
    return
  }
  saving.value = true
  try {
    const payload: AdPayload = {
      name: form.name.trim(),
      product_id: form.product_id || null,
      platform: form.platform.trim() || null,
      channel_id: form.channel_id || null,
      min_version: form.min_version.trim() || null,
      max_version: form.max_version.trim() || null,
      start_at: fromLocalDateTimeInput(form.start_at),
      end_at: fromLocalDateTimeInput(form.end_at),
      media_type: form.media_type,
      media_file_id: form.media_file_id,
      click_url: form.click_url.trim() || null,
      weight: form.weight ?? 100,
      priority: form.priority ?? 0,
      enabled: form.enabled,
    }
    if (editingId.value) {
      await updateAd(editingId.value, payload)
      ElMessage.success('广告已更新')
    } else {
      await createAd(payload)
      ElMessage.success('广告已创建')
    }
    dialogVisible.value = false
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    saving.value = false
  }
}

async function removeAd(ad: SplashAd): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定删除广告「${ad.name}」吗？`, '删除广告', {
      type: 'warning',
    })
  } catch {
    return
  }
  try {
    await deleteAd(ad.id)
    ElMessage.success('广告已删除')
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}
</script>

<template>
  <div class="ad-page">
    <div class="toolbar">
      <div>
        <div class="eyebrow">Splash Ads</div>
        <h2 style="margin: 4px 0 0; font-family: var(--font-display); font-size: 22px">
          开屏广告
        </h2>
      </div>
      <div style="flex: 1" />
      <ElButton @click="load">刷新</ElButton>
      <ElButton type="primary" @click="openCreate">新建广告</ElButton>
    </div>

    <div v-if="errorText" class="error-text">{{ errorText }}</div>

    <ElTable v-loading="loading" :data="ads" border stripe empty-text="暂无开屏广告">
      <ElTableColumn prop="name" label="名称" min-width="150" />
      <ElTableColumn label="定向" min-width="220">
        <template #default="{ row }">{{ targetingSummary(row as SplashAd) }}</template>
      </ElTableColumn>
      <ElTableColumn label="时间窗" width="190">
        <template #default="{ row }">
          <span class="muted" style="font-size: 12px">
            {{ row.start_at ? formatDate(row.start_at) : '立即' }} ~
            {{ row.end_at ? formatDate(row.end_at) : '长期' }}
          </span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="媒体" width="90">
        <template #default="{ row }">{{ row.media_type === 'video' ? '视频' : '图片' }}</template>
      </ElTableColumn>
      <ElTableColumn label="权重 / 优先级" width="120">
        <template #default="{ row }">{{ row.weight }} / {{ row.priority }}</template>
      </ElTableColumn>
      <ElTableColumn label="状态" width="80">
        <template #default="{ row }">
          <ElTag :type="row.enabled ? 'success' : 'info'" size="small">
            {{ row.enabled ? '启用' : '停用' }}
          </ElTag>
        </template>
      </ElTableColumn>
      <ElTableColumn label="展示 / 点击" width="110">
        <template #default="{ row }">{{ row.impression_count }} / {{ row.click_count }}</template>
      </ElTableColumn>
      <ElTableColumn label="操作" width="130" fixed="right">
        <template #default="{ row }">
          <ElButton size="small" link type="primary" @click="openEdit(row as SplashAd)">编辑</ElButton>
          <ElButton size="small" link type="danger" @click="removeAd(row as SplashAd)">删除</ElButton>
        </template>
      </ElTableColumn>
    </ElTable>

    <ElDialog
      v-model="dialogVisible"
      :title="editingId ? '编辑开屏广告' : '新建开屏广告'"
      width="660px"
    >
      <ElForm label-position="top">
        <div class="form-grid">
          <ElFormItem label="名称" required>
            <ElInput v-model="form.name" maxlength="120" />
          </ElFormItem>
          <ElFormItem label="媒体类型">
            <ElSelect v-model="form.media_type" style="width: 100%">
              <ElOption label="图片" value="image" />
              <ElOption label="视频" value="video" />
            </ElSelect>
          </ElFormItem>
          <ElFormItem label="媒体文件" required>
            <FileUploader
              purpose="ad"
              :accept="form.media_type === 'video' ? 'video/*' : 'image/*'"
              label="上传广告媒体"
              @uploaded="onMediaUploaded"
            />
            <div v-if="form.media_preview_url" style="margin-top: 8px">
              <img
                v-if="form.media_type === 'image'"
                :src="form.media_preview_url"
                alt="广告预览"
                style="max-width: 180px; border-radius: 10px; border: 1px solid rgba(96, 165, 250, 0.2)"
              />
              <span v-else class="muted" style="font-size: 12px">
                已选择视频文件（{{ form.media_file_id.slice(0, 8) }}…）
              </span>
            </div>
          </ElFormItem>
          <ElFormItem label="点击跳转链接">
            <ElInput v-model="form.click_url" placeholder="https://example.com（可留空）" />
          </ElFormItem>
          <ElFormItem label="目标产品">
            <ElSelect v-model="form.product_id" clearable placeholder="全部产品" style="width: 100%">
              <ElOption
                v-for="product in products"
                :key="product.id"
                :label="product.name"
                :value="product.id"
              />
            </ElSelect>
          </ElFormItem>
          <ElFormItem label="目标通道">
            <ElSelect
              v-model="form.channel_id"
              clearable
              :disabled="!form.product_id"
              placeholder="全部通道"
              style="width: 100%"
            >
              <ElOption
                v-for="channel in channels"
                :key="channel.id"
                :label="`${channel.name}（${channel.slug}）`"
                :value="channel.id"
              />
            </ElSelect>
          </ElFormItem>
          <ElFormItem label="平台">
            <ElInput v-model="form.platform" placeholder="android / ios / firmware / windows（留空不限）" />
          </ElFormItem>
          <ElFormItem label="最低版本">
            <ElInput v-model="form.min_version" placeholder="如 1.0.0（可留空）" />
          </ElFormItem>
          <ElFormItem label="最高版本">
            <ElInput v-model="form.max_version" placeholder="如 2.0.0（可留空）" />
          </ElFormItem>
          <ElFormItem label="开始时间">
            <ElInput v-model="form.start_at" type="datetime-local" />
          </ElFormItem>
          <ElFormItem label="结束时间">
            <ElInput v-model="form.end_at" type="datetime-local" />
          </ElFormItem>
          <ElFormItem label="权重（1-10000）">
            <ElInputNumber v-model="form.weight" :min="1" :max="10000" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="优先级（越大越优先）">
            <ElInputNumber v-model="form.priority" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="启用">
            <ElSwitch v-model="form.enabled" />
          </ElFormItem>
        </div>
      </ElForm>
      <template #footer>
        <ElButton @click="dialogVisible = false">取消</ElButton>
        <ElButton type="primary" :loading="saving" @click="save">保存</ElButton>
      </template>
    </ElDialog>
  </div>
</template>

<style scoped>
.ad-page {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 16px;
}

@media (max-width: 640px) {
  .form-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
