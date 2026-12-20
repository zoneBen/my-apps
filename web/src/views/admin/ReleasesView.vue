<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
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
  addArtifact,
  createRelease,
  deleteArtifact,
  deleteRelease,
  getProduct,
  listChannels,
  listReleases,
  publishRelease,
  updateRelease,
  yankRelease,
  type Channel,
  type FileDto,
  type Release,
} from '../../api/admin'
import { getErrorMessage } from '../../api/http'
import { formatBytes, formatDate } from '../../utils/format'

const route = useRoute()
const productId = computed(() => (typeof route.params.id === 'string' ? route.params.id : ''))

const productName = ref('')
const channels = ref<Channel[]>([])
const releases = ref<Release[]>([])
const selectedId = ref<string | null>(null)
const loading = ref(false)
const busy = ref(false)
const errorText = ref('')

const selected = computed(() => releases.value.find((release) => release.id === selectedId.value) ?? null)

const statusLabels: Record<string, string> = {
  draft: '草稿',
  published: '已发布',
  yanked: '已撤回',
}
const statusTypes: Record<string, 'info' | 'success' | 'warning'> = {
  draft: 'info',
  published: 'success',
  yanked: 'warning',
}
const kindOptions = [
  { value: 'firmware', label: '固件' },
  { value: 'installer', label: '安装包' },
  { value: 'image', label: '镜像' },
  { value: 'archive', label: '压缩包' },
  { value: 'checksum', label: '校验文件' },
  { value: 'signature', label: '签名文件' },
  { value: 'other', label: '其他' },
]

function channelName(channelId: string): string {
  return channels.value.find((channel) => channel.id === channelId)?.name ?? channelId
}

async function loadAll(preserveSelection = true): Promise<void> {
  if (!productId.value) return
  loading.value = true
  errorText.value = ''
  try {
    const [product, channelList, releaseResult] = await Promise.all([
      getProduct(productId.value),
      listChannels(productId.value),
      listReleases(productId.value, { page: 1, page_size: 100 }),
    ])
    productName.value = product.name
    channels.value = channelList
    releases.value = releaseResult.items
    if (
      !preserveSelection ||
      !selectedId.value ||
      !releases.value.some((release) => release.id === selectedId.value)
    ) {
      selectedId.value = releases.value[0]?.id ?? null
    }
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void loadAll()
})

watch(productId, () => {
  selectedId.value = null
  void loadAll()
})

// ---- create release dialog ----
const createVisible = ref(false)
const createForm = reactive({
  channel_id: '',
  version: '',
  platform: 'generic',
  arch: 'x86_64',
  title: '',
  notes_md: '',
  mandatory: false,
  min_supported_version: '',
  rollout_percent: 100,
})

function openCreate(): void {
  const defaultChannel = channels.value.find((channel) => channel.is_default) ?? channels.value[0]
  createForm.channel_id = defaultChannel?.id ?? ''
  createForm.version = ''
  createForm.platform = 'generic'
  createForm.arch = 'x86_64'
  createForm.title = ''
  createForm.notes_md = ''
  createForm.mandatory = false
  createForm.min_supported_version = ''
  createForm.rollout_percent = 100
  createVisible.value = true
}

async function submitCreate(): Promise<void> {
  if (!createForm.channel_id) {
    ElMessage.warning('请选择通道')
    return
  }
  if (!createForm.version.trim()) {
    ElMessage.warning('请输入版本号')
    return
  }
  busy.value = true
  try {
    const created = await createRelease(productId.value, {
      channel_id: createForm.channel_id,
      version: createForm.version.trim(),
      platform: createForm.platform.trim(),
      arch: createForm.arch.trim(),
      title: createForm.title.trim(),
      notes_md: createForm.notes_md,
      mandatory: createForm.mandatory,
      min_supported_version: createForm.min_supported_version.trim() || null,
      rollout_percent: createForm.rollout_percent ?? 100,
      artifacts: [],
    })
    createVisible.value = false
    selectedId.value = created.id
    ElMessage.success('发布草稿已创建')
    await loadAll(true)
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    busy.value = false
  }
}

// ---- selected release detail ----
const detailForm = reactive({
  title: '',
  notes_md: '',
  mandatory: false,
  min_supported_version: '',
  rollout_percent: 100,
})

watch(
  selected,
  (release) => {
    if (!release) return
    detailForm.title = release.title
    detailForm.notes_md = release.notes_md
    detailForm.mandatory = release.mandatory
    detailForm.min_supported_version = release.min_supported_version ?? ''
    detailForm.rollout_percent = release.rollout_percent
  },
  { immediate: true },
)

const isDraft = computed(() => selected.value?.status === 'draft')

async function saveDetail(): Promise<void> {
  const release = selected.value
  if (!release) return
  busy.value = true
  try {
    await updateRelease(release.id, {
      title: detailForm.title.trim(),
      notes_md: detailForm.notes_md,
      mandatory: detailForm.mandatory,
      min_supported_version: detailForm.min_supported_version.trim() || null,
      rollout_percent: detailForm.rollout_percent ?? 100,
    })
    ElMessage.success('发布信息已保存')
    await loadAll(true)
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    busy.value = false
  }
}

// ---- artifacts ----
const platformOptions = [
  'firmware',
  'android',
  'ios',
  'windows',
  'linux',
  'macos',
  'generic',
]
const archOptions = ['x86_64', 'amd64', 'arm64', 'aarch64', 'armv7', 'armhf', 'any']

const artifactKind = ref('firmware')
const linkDialogVisible = ref(false)
const linkSaving = ref(false)
const linkError = ref('')
const linkForm = reactive({
  name: '',
  url: '',
  kind: 'firmware',
  sha256: '',
  sizeBytes: 0,
})

function openLinkDialog(): void {
  linkForm.name = ''
  linkForm.url = ''
  linkForm.kind = artifactKind.value
  linkForm.sha256 = ''
  linkForm.sizeBytes = 0
  linkError.value = ''
  linkDialogVisible.value = true
}

async function submitLinkArtifact(): Promise<void> {
  const release = selected.value
  if (!release) return
  if (release.status !== 'draft') {
    linkError.value = '仅草稿版本可以添加制品'
    return
  }
  const name = linkForm.name.trim()
  const url = linkForm.url.trim()
  const sha256 = linkForm.sha256.trim()
  if (!name) {
    linkError.value = '请输入显示名称'
    return
  }
  if (!/^https?:\/\/\S+$/i.test(url)) {
    linkError.value = '请输入合法的 http/https 外部链接'
    return
  }
  if (sha256 && !/^[0-9a-fA-F]{64}$/.test(sha256)) {
    linkError.value = 'SHA-256 必须是 64 位十六进制字符串'
    return
  }
  const sizeBytes = linkForm.sizeBytes ?? 0
  if (!Number.isInteger(sizeBytes) || sizeBytes < 0) {
    linkError.value = '文件大小必须是非负整数'
    return
  }
  linkSaving.value = true
  linkError.value = ''
  try {
    await addArtifact(release.id, {
      url,
      name,
      kind: linkForm.kind,
      sha256: sha256 || undefined,
      size_bytes: sizeBytes,
    })
    linkDialogVisible.value = false
    ElMessage.success('链接制品已添加')
    await loadAll(true)
  } catch (error: unknown) {
    linkError.value = getErrorMessage(error)
  } finally {
    linkSaving.value = false
  }
}

async function onArtifactUploaded(file: FileDto): Promise<void> {
  const release = selected.value
  if (!release) return
  if (release.status !== 'draft') {
    ElMessage.warning('仅草稿版本可以添加制品')
    return
  }
  busy.value = true
  try {
    await addArtifact(release.id, {
      file_id: file.id,
      name: file.original_name,
      kind: artifactKind.value,
    })
    ElMessage.success('制品已添加')
    await loadAll(true)
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    busy.value = false
  }
}

async function removeArtifact(artifactId: string): Promise<void> {
  const release = selected.value
  if (!release) return
  try {
    await ElMessageBox.confirm('确定移除该制品吗？', '移除制品', { type: 'warning' })
  } catch {
    return
  }
  try {
    await deleteArtifact(release.id, artifactId)
    ElMessage.success('制品已移除')
    await loadAll(true)
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}

async function handlePublish(): Promise<void> {
  const release = selected.value
  if (!release) return
  try {
    await ElMessageBox.confirm(
      `确定发布 v${release.version} 吗？发布后制品将对外可下载。`,
      '发布版本',
      { type: 'warning' },
    )
  } catch {
    return
  }
  busy.value = true
  try {
    await publishRelease(release.id)
    ElMessage.success('版本已发布')
    await loadAll(true)
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    busy.value = false
  }
}

async function handleYank(): Promise<void> {
  const release = selected.value
  if (!release) return
  try {
    await ElMessageBox.confirm(`确定撤回 v${release.version} 吗？撤回后不再下发新升级。`, '撤回报', {
      type: 'warning',
    })
  } catch {
    return
  }
  busy.value = true
  try {
    await yankRelease(release.id)
    ElMessage.success('版本已撤回')
    await loadAll(true)
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    busy.value = false
  }
}

async function handleDelete(): Promise<void> {
  const release = selected.value
  if (!release) return
  try {
    await ElMessageBox.confirm(`确定删除草稿 v${release.version} 吗？`, '删除草稿', {
      type: 'warning',
    })
  } catch {
    return
  }
  busy.value = true
  try {
    await deleteRelease(release.id)
    selectedId.value = null
    ElMessage.success('草稿已删除')
    await loadAll(false)
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div v-loading="loading" class="releases-page">
    <div class="edit-header">
      <div>
        <RouterLink :to="{ name: 'admin-product-edit', params: { id: productId } }" class="back-link">
          ← 返回产品编辑
        </RouterLink>
        <h2>{{ productName || '产品' }} · 版本与发布</h2>
      </div>
      <ElButton type="primary" @click="openCreate">新建发布草稿</ElButton>
    </div>

    <div v-if="errorText" class="error-text" style="margin-bottom: 12px">{{ errorText }}</div>

    <div class="releases-grid">
      <section class="panel-card">
        <h3>发布列表</h3>
        <ElTable
          :data="releases"
          size="small"
          empty-text="暂无发布，点击右上角创建草稿"
          highlight-current-row
          @row-click="(row: Release) => (selectedId = row.id)"
        >
          <ElTableColumn label="版本" min-width="120">
            <template #default="{ row }">
              <strong>v{{ row.version }}</strong>
              <div class="muted" style="font-size: 12px">{{ row.title }}</div>
            </template>
          </ElTableColumn>
          <ElTableColumn label="通道" width="110">
            <template #default="{ row }">{{ channelName(row.channel_id) }}</template>
          </ElTableColumn>
          <ElTableColumn label="平台 / 架构" width="140">
            <template #default="{ row }">
              <span class="muted" style="font-size: 12px">{{ row.platform }} / {{ row.arch }}</span>
            </template>
          </ElTableColumn>
          <ElTableColumn label="状态" width="90">
            <template #default="{ row }">
              <ElTag :type="statusTypes[row.status] ?? 'info'" size="small">
                {{ statusLabels[row.status] ?? row.status }}
              </ElTag>
            </template>
          </ElTableColumn>
          <ElTableColumn label="操作" width="80">
            <template #default="{ row }">
              <ElButton size="small" link type="primary" @click.stop="selectedId = row.id">
                {{ selectedId === row.id ? '当前' : '查看' }}
              </ElButton>
            </template>
          </ElTableColumn>
        </ElTable>
      </section>

      <section class="panel-card">
        <template v-if="selected">
          <div class="detail-head">
            <div>
              <div class="eyebrow">Release v{{ selected.version }}</div>
              <h3 style="margin: 4px 0 0">
                {{ selected.title || '未命名发布' }}
                <ElTag :type="statusTypes[selected.status] ?? 'info'" size="small" style="margin-left: 8px">
                  {{ statusLabels[selected.status] ?? selected.status }}
                </ElTag>
              </h3>
              <p class="muted" style="font-size: 12px; margin: 4px 0 0">
                通道：{{ channelName(selected.channel_id) }} · {{ selected.platform }} / {{ selected.arch }}
                <template v-if="selected.published_at"> · 发布于 {{ formatDate(selected.published_at) }}</template>
              </p>
            </div>
            <div class="detail-actions">
              <ElButton v-if="isDraft" size="small" type="primary" :loading="busy" @click="handlePublish">
                发布版本
              </ElButton>
              <ElButton v-if="selected.status === 'published'" size="small" type="warning" :loading="busy" @click="handleYank">
                撤回
              </ElButton>
              <ElButton v-if="isDraft" size="small" type="danger" :loading="busy" @click="handleDelete">
                删除草稿
              </ElButton>
            </div>
          </div>

          <ElForm label-position="top" style="margin-top: 16px">
            <div class="form-grid">
              <ElFormItem label="标题">
                <ElInput v-model="detailForm.title" maxlength="200" placeholder="版本标题" />
              </ElFormItem>
              <ElFormItem label="最低支持版本">
                <ElInput
                  v-model="detailForm.min_supported_version"
                  :disabled="!isDraft"
                  placeholder="如 1.0.0（可留空）"
                />
              </ElFormItem>
              <ElFormItem label="灰度比例（0-100）">
                <ElInputNumber
                  v-model="detailForm.rollout_percent"
                  :min="0"
                  :max="100"
                  :disabled="!isDraft"
                  style="width: 100%"
                />
              </ElFormItem>
              <ElFormItem label="强制升级">
                <ElSwitch v-model="detailForm.mandatory" :disabled="!isDraft" />
              </ElFormItem>
            </div>
            <ElFormItem label="更新日志（Markdown）">
              <ElInput v-model="detailForm.notes_md" type="textarea" :rows="4" placeholder="更新内容说明" />
            </ElFormItem>
          </ElForm>
          <div style="display: flex; justify-content: flex-end">
            <ElButton size="small" :loading="busy" @click="saveDetail">保存发布信息</ElButton>
          </div>

          <div class="artifacts-head">
            <h4>制品文件</h4>
            <div v-if="isDraft" class="artifact-add">
              <ElSelect v-model="artifactKind" size="small" style="width: 140px">
                <ElOption
                  v-for="option in kindOptions"
                  :key="option.value"
                  :label="option.label"
                  :value="option.value"
                />
              </ElSelect>
              <FileUploader purpose="artifact" label="上传并添加制品" @uploaded="onArtifactUploaded" />
              <ElButton size="small" @click="openLinkDialog">添加链接制品</ElButton>
            </div>
          </div>

          <ElTable :data="selected.artifacts" size="small" empty-text="暂无制品，发布前至少添加一个制品">
            <ElTableColumn label="文件名" min-width="180">
              <template #default="{ row }">
                <span class="artifact-name-cell">
                  <span>{{ row.name }}</span>
                  <ElTag v-if="row.is_external" size="small" type="warning">外链</ElTag>
                </span>
              </template>
            </ElTableColumn>
            <ElTableColumn label="类型" width="90">
              <template #default="{ row }">
                {{ kindOptions.find((option) => option.value === row.kind)?.label ?? row.kind }}
              </template>
            </ElTableColumn>
            <ElTableColumn label="大小" width="100">
              <template #default="{ row }">
                <template v-if="row.is_external">
                  {{ row.size_bytes > 0 ? formatBytes(row.size_bytes) : '外链' }}
                </template>
                <template v-else>{{ formatBytes(row.size_bytes) }}</template>
              </template>
            </ElTableColumn>
            <ElTableColumn label="SHA-256" width="140">
              <template #default="{ row }">
                <code v-if="row.sha256" class="mono" :title="row.sha256">
                  {{ row.sha256.slice(0, 12) }}…
                </code>
                <span v-else class="muted">—</span>
              </template>
            </ElTableColumn>
            <ElTableColumn label="操作" width="130">
              <template #default="{ row }">
                <a :href="row.file_url" target="_blank" rel="noopener" class="table-link">
                  {{ row.is_external ? '打开' : '下载' }}
                </a>
                <ElButton
                  v-if="isDraft"
                  size="small"
                  link
                  type="danger"
                  @click="removeArtifact(row.id)"
                >
                  移除
                </ElButton>
              </template>
            </ElTableColumn>
          </ElTable>
        </template>
        <div v-else class="empty-detail">
          <p class="muted">请选择左侧的一个发布版本，或创建一个新的发布草稿。</p>
        </div>
      </section>
    </div>

    <ElDialog v-model="createVisible" title="新建发布草稿" width="560px">
      <ElForm label-position="top">
        <div class="form-grid">
          <ElFormItem label="升级通道" required>
            <ElSelect v-model="createForm.channel_id" style="width: 100%">
              <ElOption
                v-for="channel in channels"
                :key="channel.id"
                :label="`${channel.name}（${channel.slug}）${channel.is_default ? ' · 默认' : ''}`"
                :value="channel.id"
              />
            </ElSelect>
          </ElFormItem>
          <ElFormItem label="版本号（SemVer）" required>
            <ElInput v-model="createForm.version" placeholder="如 1.2.0 或 1.2.0-beta.1" />
          </ElFormItem>
          <ElFormItem label="平台">
            <ElSelect
              v-model="createForm.platform"
              filterable
              allow-create
              default-first-option
              placeholder="选择或输入平台"
              style="width: 100%"
            >
              <ElOption
                v-for="option in platformOptions"
                :key="option"
                :label="option"
                :value="option"
              />
            </ElSelect>
          </ElFormItem>
          <ElFormItem label="架构">
            <ElSelect
              v-model="createForm.arch"
              filterable
              allow-create
              default-first-option
              placeholder="选择或输入架构"
              style="width: 100%"
            >
              <ElOption
                v-for="option in archOptions"
                :key="option"
                :label="option"
                :value="option"
              />
            </ElSelect>
          </ElFormItem>
          <ElFormItem label="标题">
            <ElInput v-model="createForm.title" placeholder="版本标题" />
          </ElFormItem>
          <ElFormItem label="最低支持版本">
            <ElInput v-model="createForm.min_supported_version" placeholder="可留空" />
          </ElFormItem>
          <ElFormItem label="灰度比例（0-100）">
            <ElInputNumber v-model="createForm.rollout_percent" :min="0" :max="100" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="强制升级">
            <ElSwitch v-model="createForm.mandatory" />
          </ElFormItem>
        </div>
        <ElFormItem label="更新日志（Markdown）">
          <ElInput v-model="createForm.notes_md" type="textarea" :rows="4" />
        </ElFormItem>
      </ElForm>
      <template #footer>
        <ElButton @click="createVisible = false">取消</ElButton>
        <ElButton type="primary" :loading="busy" @click="submitCreate">创建草稿</ElButton>
      </template>
    </ElDialog>

    <ElDialog v-model="linkDialogVisible" title="添加链接制品" width="560px">
      <ElForm label-position="top" @submit.prevent>
        <div class="form-grid">
          <ElFormItem label="显示名称" required>
            <ElInput
              v-model="linkForm.name"
              maxlength="255"
              placeholder="如：fw-1.3.0.bin"
              @keyup.enter="submitLinkArtifact"
            />
          </ElFormItem>
          <ElFormItem label="制品类型">
            <ElSelect v-model="linkForm.kind" style="width: 100%">
              <ElOption
                v-for="option in kindOptions"
                :key="option.value"
                :label="option.label"
                :value="option.value"
              />
            </ElSelect>
          </ElFormItem>
        </div>
        <ElFormItem label="外部链接" required>
          <ElInput
            v-model="linkForm.url"
            maxlength="2048"
            placeholder="https://downloads.example.com/fw-1.3.0.bin"
            @keyup.enter="submitLinkArtifact"
          />
        </ElFormItem>
        <div class="form-grid">
          <ElFormItem label="SHA-256（可选）">
            <ElInput v-model="linkForm.sha256" maxlength="64" placeholder="64 位十六进制校验和" />
          </ElFormItem>
          <ElFormItem label="文件大小（字节，可选）">
            <ElInputNumber
              v-model="linkForm.sizeBytes"
              :min="0"
              :step="1"
              :precision="0"
              style="width: 100%"
            />
          </ElFormItem>
        </div>
        <p class="link-hint">
          客户端将直接通过该链接下载制品；填写校验和与大小后，客户端可进行完整性校验。
        </p>
        <p v-if="linkError" class="link-error">{{ linkError }}</p>
      </ElForm>
      <template #footer>
        <ElButton @click="linkDialogVisible = false">取消</ElButton>
        <ElButton type="primary" :loading="linkSaving" @click="submitLinkArtifact">添加</ElButton>
      </template>
    </ElDialog>
  </div>
</template>

<style scoped>
.releases-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.edit-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-end;
  gap: 16px;
  flex-wrap: wrap;
}

.edit-header h2 {
  margin: 6px 0 0;
  font-family: var(--font-display);
  font-size: 24px;
}

.back-link {
  font-size: 13px;
  color: var(--color-ink-muted);
}

.releases-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.5fr);
  gap: var(--space-4);
  align-items: start;
}

.panel-card {
  background: linear-gradient(158deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: var(--radius-md);
  padding: var(--space-5);
  backdrop-filter: blur(16px);
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.3);
}

.panel-card h3 {
  margin: 0 0 12px;
  font-size: 16px;
}

.panel-card h4 {
  margin: 0;
  font-size: 14px;
}

.detail-head {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.detail-actions {
  display: flex;
  gap: 8px;
  align-items: flex-start;
  flex-wrap: wrap;
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 16px;
}

.artifacts-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  margin: 20px 0 10px;
  padding-top: 16px;
  border-top: 1px solid rgba(96, 165, 250, 0.14);
}

.artifact-add {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}

.artifact-name-cell {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}

.link-hint {
  margin: 0 0 10px;
  font-size: 12px;
  line-height: 1.65;
  color: var(--color-ink-faint);
}

.link-error {
  margin: 0;
  padding: 8px 12px;
  border-radius: 10px;
  border: 1px solid rgba(251, 113, 133, 0.3);
  background: rgba(251, 113, 133, 0.08);
  color: var(--color-danger);
  font-size: 13px;
}

.mono {
  font-family: var(--font-mono);
  font-size: 12px;
}

.table-link {
  color: var(--el-color-primary);
  font-size: 12px;
  margin-right: 8px;
}

.empty-detail {
  padding: 48px 0;
  text-align: center;
}

@media (max-width: 1100px) {
  .releases-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}

@media (max-width: 640px) {
  .form-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
