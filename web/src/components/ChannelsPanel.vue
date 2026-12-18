<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import {
  ElButton,
  ElCheckbox,
  ElInput,
  ElMessage,
  ElMessageBox,
  ElTable,
  ElTableColumn,
  ElTag,
} from 'element-plus'
import {
  createChannel,
  deleteChannel,
  listChannels,
  updateChannel,
  type Channel,
} from '../api/admin'
import { getErrorMessage } from '../api/http'

const props = defineProps<{ productId: string }>()

const channels = ref<Channel[]>([])
const loading = ref(false)
const adding = ref(false)
const errorText = ref('')
const newChannel = reactive({ slug: '', name: '', is_default: false })

async function load(): Promise<void> {
  loading.value = true
  errorText.value = ''
  try {
    channels.value = await listChannels(props.productId)
  } catch (error: unknown) {
    errorText.value = getErrorMessage(error)
  } finally {
    loading.value = false
  }
}

watch(() => props.productId, load, { immediate: true })

async function handleAdd(): Promise<void> {
  if (!newChannel.slug.trim() || !newChannel.name.trim()) {
    ElMessage.warning('请填写通道标识和名称')
    return
  }
  adding.value = true
  try {
    await createChannel(props.productId, {
      slug: newChannel.slug.trim(),
      name: newChannel.name.trim(),
      is_default: newChannel.is_default,
    })
    newChannel.slug = ''
    newChannel.name = ''
    newChannel.is_default = false
    ElMessage.success('通道已创建')
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  } finally {
    adding.value = false
  }
}

async function setAsDefault(channel: Channel): Promise<void> {
  try {
    await updateChannel(channel.id, {
      slug: channel.slug,
      name: channel.name,
      description: channel.description,
      is_default: true,
      sort_order: channel.sort_order,
    })
    ElMessage.success('已设为默认通道')
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}

async function removeChannel(channel: Channel): Promise<void> {
  try {
    await ElMessageBox.confirm(`确定删除通道「${channel.name}」吗？`, '删除通道', {
      type: 'warning',
    })
  } catch {
    return
  }
  try {
    await deleteChannel(channel.id)
    ElMessage.success('通道已删除')
    await load()
  } catch (error: unknown) {
    ElMessage.error(getErrorMessage(error))
  }
}
</script>

<template>
  <section class="panel-card">
    <div class="panel-card__head">
      <div>
        <h2>升级通道</h2>
        <p class="muted">每个产品至少保留一个默认通道；发布版本归属于某个通道。</p>
      </div>
      <ElButton size="small" :loading="loading" @click="load">刷新</ElButton>
    </div>

    <ElTable v-loading="loading" :data="channels" size="small" empty-text="暂无通道">
      <ElTableColumn prop="slug" label="标识" width="140" />
      <ElTableColumn prop="name" label="名称" min-width="140" />
      <ElTableColumn label="默认" width="90">
        <template #default="{ row }">
          <ElTag v-if="row.is_default" type="success" size="small">默认</ElTag>
          <span v-else class="muted">—</span>
        </template>
      </ElTableColumn>
      <ElTableColumn label="操作" width="200">
        <template #default="{ row }">
          <ElButton
            v-if="!row.is_default"
            size="small"
            link
            type="primary"
            @click="setAsDefault(row as Channel)"
          >
            设为默认
          </ElButton>
          <ElButton
            size="small"
            link
            type="danger"
            :disabled="row.is_default"
            @click="removeChannel(row as Channel)"
          >
            删除
          </ElButton>
        </template>
      </ElTableColumn>
    </ElTable>

    <div class="channel-add">
      <ElInput v-model="newChannel.slug" size="small" placeholder="通道标识（如 beta）" style="width: 180px" />
      <ElInput v-model="newChannel.name" size="small" placeholder="通道名称（如 测试版）" style="width: 200px" />
      <ElCheckbox v-model="newChannel.is_default" size="small">设为默认</ElCheckbox>
      <ElButton size="small" type="primary" :loading="adding" @click="handleAdd">添加通道</ElButton>
    </div>
    <div v-if="errorText" class="error-text">{{ errorText }}</div>
  </section>
</template>

<style scoped>
.channel-add {
  margin-top: 12px;
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}
</style>
