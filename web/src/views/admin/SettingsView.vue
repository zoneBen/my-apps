<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import {
  ElButton,
  ElForm,
  ElFormItem,
  ElInput,
  ElInputNumber,
  ElMessage,
} from 'element-plus'
import { getSettings, updateSettings } from '../../api/admin'
import { getErrorMessage } from '../../api/http'

const loading = ref(false)
const saving = ref(false)
const errorText = ref('')

const form = reactive({
  siteName: 'AppHub',
  likeWeight: 5,
  viewWeight: 1,
  downloadWeight: 3,
  gravity: 1.5,
  recomputeInterval: 300,
})

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    const values = await getSettings()
    form.siteName = String(values['site.name'] ?? 'AppHub')
    form.likeWeight = Number(values['hot.like_weight'] ?? 5)
    form.viewWeight = Number(values['hot.view_weight'] ?? 1)
    form.downloadWeight = Number(values['hot.download_weight'] ?? 3)
    form.gravity = Number(values['hot.gravity'] ?? 1.5)
    form.recomputeInterval = Number(values['hot.recompute_interval_sec'] ?? 300)
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

async function save(): Promise<void> {
  if (!form.siteName.trim()) {
    ElMessage.warning('站点名称不能为空')
    return
  }
  saving.value = true
  errorText.value = ''
  try {
    const values = await updateSettings({
      'site.name': form.siteName.trim(),
      'hot.like_weight': form.likeWeight,
      'hot.view_weight': form.viewWeight,
      'hot.download_weight': form.downloadWeight,
      'hot.gravity': form.gravity,
      'hot.recompute_interval_sec': form.recomputeInterval,
    })
    form.siteName = String(values['site.name'] ?? form.siteName)
    ElMessage.success('设置已保存')
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
    ElMessage.error(errorText.value)
  } finally {
    saving.value = false
  }
}

onMounted(() => {
  void load()
})
</script>

<template>
  <div v-loading="loading" class="settings-page">
    <section class="panel-card">
      <h2>站点设置</h2>
      <p class="muted" style="font-size: 13px; margin: 0 0 16px">
        影响公开站点展示与后续“最火作品”热度计算。运行参数（端口、数据库等）请在配置文件中修改。
      </p>
      <div v-if="errorText" class="error-text" style="margin-bottom: 12px">{{ errorText }}</div>

      <ElForm label-position="top">
        <div class="form-grid">
          <ElFormItem label="站点名称">
            <ElInput v-model="form.siteName" maxlength="100" />
          </ElFormItem>
          <ElFormItem label="热度重算周期（秒）">
            <ElInputNumber v-model="form.recomputeInterval" :min="30" :step="30" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="点赞权重">
            <ElInputNumber v-model="form.likeWeight" :min="0" :step="0.5" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="浏览权重">
            <ElInputNumber v-model="form.viewWeight" :min="0" :step="0.5" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="下载权重">
            <ElInputNumber v-model="form.downloadWeight" :min="0" :step="0.5" style="width: 100%" />
          </ElFormItem>
          <ElFormItem label="时间衰减指数">
            <ElInputNumber v-model="form.gravity" :min="0.1" :step="0.1" style="width: 100%" />
          </ElFormItem>
        </div>
      </ElForm>
      <ElButton type="primary" :loading="saving" @click="save">保存设置</ElButton>
    </section>
  </div>
</template>

<style scoped>
.panel-card {
  background: linear-gradient(158deg, rgba(14, 29, 64, 0.62), rgba(5, 12, 32, 0.58));
  border: 1px solid rgba(96, 165, 250, 0.16);
  border-radius: var(--radius-md);
  padding: var(--space-5);
  max-width: 760px;
  backdrop-filter: blur(16px);
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.3);
}

.panel-card h2 {
  margin: 0 0 6px;
  font-family: var(--font-display);
  font-size: 20px;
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
