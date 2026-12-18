<script setup lang="ts">
const tiles = [
  { label: '实时在线', value: '—', hint: '心跳窗口内设备数（M3 接入）' },
  { label: '当前安装量', value: '—', hint: '未卸载设备总数（M3 接入）' },
  { label: '累计安装量', value: '—', hint: '安装事件累计（M3 接入）' },
  { label: '今日下载', value: '—', hint: '制品下载计数（M2 接入）' },
]
</script>

<template>
  <div class="dashboard">
    <div class="dashboard__stats">
      <div v-for="tile in tiles" :key="tile.label" class="dashboard__tile">
        <span class="eyebrow">{{ tile.label }}</span>
        <strong>{{ tile.value }}</strong>
        <span class="muted">{{ tile.hint }}</span>
      </div>
    </div>

    <div class="admin-page">
      <h2>后台骨架已就绪</h2>
      <p>
        产品、通道、发布与分片上传在 M1 实现；公开站互动与搜索在 M2 实现；心跳、升级通道、
        开屏广告、安全通知与看板在 M3 实现；Open API Key 与 AI 自动上传在 M6 实现。
      </p>
    </div>
  </div>
</template>

<style scoped>
.dashboard {
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
}

.dashboard__stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  gap: var(--space-4);
}

.dashboard__tile {
  background: #ffffff;
  border: 1px solid #e5e7eb;
  border-radius: 8px;
  padding: var(--space-5);
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.dashboard__tile strong {
  font-family: var(--font-mono);
  font-size: 30px;
  line-height: 1.2;
}

.dashboard__tile .muted {
  font-size: 12px;
}
</style>
