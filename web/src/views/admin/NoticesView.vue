<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import {
  ElButton,
  ElDialog,
  ElForm,
  ElFormItem,
  ElInput,
  ElMessage,
  ElMessageBox,
  ElOption,
  ElSelect,
  ElSwitch,
  ElTable,
  ElTableColumn,
  ElTag,
} from 'element-plus'
import {
  createNotice,
  deleteNotice,
  listChannels,
  listNotices,
  listProducts,
  updateNotice,
  type AdminProductListItem,
  type Channel,
  type NoticeItem,
  type NoticePayload,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { fromLocalDateTimeInput, toLocalDateTimeInput } from '../../utils/datetime'
import { formatDate } from '../../utils/format'

const notices = ref<NoticeItem[]>([])
const products = ref<AdminProductListItem[]>([])
const channels = ref<Channel[]>([])
const loading = ref(false)
const saving = ref(false)
const errorText = ref('')
const dialogVisible = ref(false)
const editingId = ref<string | null>(null)

const form = reactive({
  title: '',
  content_md: '',
  severity: 'info' as 'info' | 'warning' | 'critical',
  product_id: '',
  platform: '',
  channel_id: '',
  min_version: '',
  max_version: '',
  start_at: '',
  end_at: '',
  pinned: false,
  requires_ack: false,
  enabled: true,
})

const severityLabels: Record<string, string> = {
  info: '提示',
  warning: '警告',
  critical: '严重',
}
const severityTypes: Record<string, 'info' | 'warning' | 'danger'> = {
  info: 'info',
  warning: 'warning',
  critical: 'danger',
}

function resetForm(): void {
  form.title = ''
  form.content_md = ''
  form.severity = 'info'
  form.product_id = ''
  form.platform = ''
  form.channel_id = ''
  form.min_version = ''
  form.max_version = ''
  form.start_at = ''
  form.end_at = ''
  form.pinned = false
  form.requires_ack = false
  form.enabled = true
}

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    const [noticeList, productResult] = await Promise.all([
      listNotices(),
      listProducts({ page: 1, page_size: 100 }),
    ])
    notices.value = noticeList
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

function targetingSummary(notice: NoticeItem): string {
  const parts = [productName(notice.product_id), notice.platform || '全平台']
  if (notice.channel_id) parts.push(channelName(notice.channel_id))
  if (notice.min_version || notice.max_version) {
    parts.push(`${notice.min_version || '…'} ~ ${notice.max_version || '…'}`)
  }
  return parts.join(' · ')
}

function openCreate(): void {
  editingId.value = null
  resetForm()
  dialogVisible.value = true
}

function openEdit(notice: NoticeItem): void {
  editingId.value = notice.id
  resetForm()
  form.title = notice.title
  form.content_md = notice.content_md
  form.severity = notice.severity
  form.product_id = notice.product_id ?? ''
  form.platform = notice.platform ?? ''
  form.channel_id = notice.channel_id ?? ''
  form.min_version = notice.min_version ?? ''
  form.max_version = notice.max_version ?? ''
  form.start_at = toLocalDateTimeInput(notice.start_at)
  form.end_at = toLocalDateTimeInput(notice.end_at)
  form.pinned = notice.pinned
  form.requires_ack = notice.requires_ack
  form.enabled = notice.enabled
  dialogVisible.value = true
}

async function save(): Promise<void> {
  if (!form.title.trim()) {
    ElMessage.warning('请输入通知标题')
    return
  }
  if (!form.content_md.trim()) {
    ElMessage.warning('请输入通知内容')
    return
  }
  saving.value = true
  try {
    const payload: NoticePayload = {
      title: form.title.trim(),
      content_md: form.content_md,
      severity: form.severity,
      product_id: form.product_id || null,
      platform: form.platform.trim() || null,
      channel_id: form.channel_id || null,
      min_version: form.min_version.trim() || null,
      max_version: form.max_version.trim() || null,
      start_at: fromLocalDateTimeInput(form.start_at),
      end_at: fromLocalDateTimeInput(form.end_at),
      pinned: form.pinned,
      requires_ack: form.requires_ack,
      enabled: form.enabled,
    }
    if (editingId.value) {
      await updateNotice(editingId.value, payload)
      ElMessage.success('通知已更新')
    } else {
      await createNotice(payload)
      ElMessage.success('通知已创建')
    }
    dialogVisible.value = false
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    saving.value = false
  }
}

async function removeNotice(notice: NoticeItem): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定删除通知「${notice.title}」吗？`, '删除通知', {
      type: 'warning',
    })
  } catch {
    return
  }
  try {
    await deleteNotice(notice.id)
    ElMessage.success('通知已删除')
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}
</script>

<template>
  <div class="notice-page">
    <div class="toolbar">
      <div>
        <div class="eyebrow">Security Notices</div>
        <h2 style="margin: 4px 0 0; font-family: var(--font-display); font-size: 22px">
          安全通知
        </h2>
      </div>
      <div style="flex: 1" />
      <ElButton @click="load">刷新</ElButton>
      <ElButton type="primary" @click="openCreate">新建通知</ElButton>
    </div>

    <div v-if="errorText" class="error-text">{{ errorText }}</div>

    <ElTable v-loading="loading" :data="notices" border stripe empty-text="暂无安全通知">
      <ElTableColumn prop="title" label="标题" min-width="180" />
      <ElTableColumn label="级别" width="90">
        <template #default="{ row }">
          <ElTag :type="severityTypes[row.severity] ?? 'info'" size="small">
            {{ severityLabels[row.severity] ?? row.severity }}
          </ElTag>
        </template>
      </ElTableColumn>
      <ElTableColumn label="定向" min-width="220">
        <template #default="{ row }">{{ targetingSummary(row as NoticeItem) }}</template>
      </ElTableColumn>
      <ElTableColumn label="时间窗" width="190">
        <template #default="{ row }">
          <span class="muted" style="font-size: 12px">
            {{ row.start_at ? formatDate(row.start_at) : '立即' }} ~
            {{ row.end_at ? formatDate(row.end_at) : '长期' }}
          </span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="标记" width="130">
        <template #default="{ row }">
          <ElTag v-if="row.pinned" size="small" type="warning">置顶</ElTag>
          <ElTag v-if="row.requires_ack" size="small" type="info">需确认</ElTag>
          <span v-if="!row.pinned && !row.requires_ack" class="muted">—</span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="状态" width="80">
        <template #default="{ row }">
          <ElTag :type="row.enabled ? 'success' : 'info'" size="small">
            {{ row.enabled ? '启用' : '停用' }}
          </ElTag>
        </template>
      </ElTableColumn>
      <ElTableColumn label="操作" width="130" fixed="right">
        <template #default="{ row }">
          <ElButton size="small" link type="primary" @click="openEdit(row as NoticeItem)">编辑</ElButton>
          <ElButton size="small" link type="danger" @click="removeNotice(row as NoticeItem)">删除</ElButton>
        </template>
      </ElTableColumn>
    </ElTable>

    <ElDialog
      v-model="dialogVisible"
      :title="editingId ? '编辑安全通知' : '新建安全通知'"
      width="660px"
    >
      <ElForm label-position="top">
        <ElFormItem label="标题" required>
          <ElInput v-model="form.title" maxlength="200" />
        </ElFormItem>
        <ElFormItem label="通知内容（Markdown）" required>
          <ElInput v-model="form.content_md" type="textarea" :rows="6" />
        </ElFormItem>
        <div class="form-grid">
          <ElFormItem label="级别">
            <ElSelect v-model="form.severity" style="width: 100%">
              <ElOption label="提示" value="info" />
              <ElOption label="警告" value="warning" />
              <ElOption label="严重" value="critical" />
            </ElSelect>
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
            <ElInput v-model="form.platform" placeholder="android / ios / firmware（留空不限）" />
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
          <ElFormItem label="置顶">
            <ElSwitch v-model="form.pinned" />
          </ElFormItem>
          <ElFormItem label="需要用户确认">
            <ElSwitch v-model="form.requires_ack" />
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
.notice-page {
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
