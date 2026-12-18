<script setup lang="ts">
import { computed, ref } from 'vue'
import { ElButton, ElProgress } from 'element-plus'
import type { FileDto } from '../api/admin'
import { uploadFile, UploadError } from '../api/upload'
import { formatBytes } from '../utils/format'

const props = withDefaults(
  defineProps<{
    purpose?: string
    accept?: string
    label?: string
    disabled?: boolean
  }>(),
  {
    purpose: 'artifact',
    accept: '',
    label: '选择文件',
    disabled: false,
  },
)

const emit = defineEmits<{
  (event: 'uploaded', file: FileDto): void
}>()

const inputEl = ref<HTMLInputElement | null>(null)
const uploading = ref(false)
const percent = ref(0)
const statusText = ref('')
const errorText = ref('')
const lastFile = ref<FileDto | null>(null)
const resumeUploadId = ref<string | null>(null)
let currentFile: File | null = null

const canResume = computed(() => resumeUploadId.value !== null && !uploading.value && currentFile !== null)

function trigger(): void {
  inputEl.value?.click()
}

async function onFileChange(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  currentFile = file
  resumeUploadId.value = null
  await start(file, undefined)
}

async function start(file: File, existingUploadId?: string): Promise<void> {
  uploading.value = true
  errorText.value = ''
  percent.value = 0
  resumeUploadId.value = null
  statusText.value = existingUploadId ? '继续上传…' : '计算校验和…'
  try {
    const uploaded = await uploadFile(file, {
      purpose: props.purpose,
      uploadId: existingUploadId,
      onProgress: (value, phase) => {
        percent.value = value
        if (phase === 'hashing') statusText.value = '计算校验和…'
        else if (phase === 'completing') statusText.value = '校验并合并文件…'
        else statusText.value = `上传中 ${value}%`
      },
    })
    lastFile.value = uploaded
    statusText.value = '上传完成'
    percent.value = 100
    emit('uploaded', uploaded)
    currentFile = null
  } catch (error: unknown) {
    if (error instanceof UploadError && error.uploadId) {
      resumeUploadId.value = error.uploadId
    }
    errorText.value = error instanceof Error ? error.message : '上传失败'
    statusText.value = ''
  } finally {
    uploading.value = false
  }
}

async function retry(): Promise<void> {
  const uploadId = resumeUploadId.value
  if (!currentFile || !uploadId) return
  await start(currentFile, uploadId)
}
</script>

<template>
  <div class="file-uploader">
    <input
      ref="inputEl"
      class="file-uploader__input"
      type="file"
      :accept="accept"
      :disabled="disabled || uploading"
      @change="onFileChange"
    />
    <div class="file-uploader__row">
      <el-button
        size="small"
        :disabled="disabled || uploading"
        :loading="uploading"
        @click="trigger"
      >
        {{ label }}
      </el-button>
      <el-button v-if="canResume" size="small" type="primary" @click="retry">
        继续上传
      </el-button>
      <span v-if="statusText" class="file-uploader__status">{{ statusText }}</span>
    </div>
    <el-progress
      v-if="uploading || percent > 0"
      :percentage="percent"
      :stroke-width="6"
      style="margin-top: 8px"
    />
    <div v-if="errorText" class="error-text" style="margin-top: 6px">{{ errorText }}</div>
    <div v-if="lastFile" class="file-uploader__result">
      已上传：{{ lastFile.original_name }}（{{ formatBytes(lastFile.size_bytes) }}）
      <span class="muted">SHA-256 {{ lastFile.sha256.slice(0, 12) }}…</span>
    </div>
  </div>
</template>

<style scoped>
.file-uploader__input {
  display: none;
}

.file-uploader__row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.file-uploader__status {
  font-size: 12px;
  color: var(--color-ink-muted);
}

.file-uploader__result {
  margin-top: 6px;
  font-size: 12px;
  color: var(--color-success);
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
</style>
