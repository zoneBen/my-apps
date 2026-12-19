<script setup lang="ts">
import { computed } from 'vue'

interface Series {
  name: string
  color: string
  values: number[]
}

const props = defineProps<{
  labels: string[]
  series: Series[]
  height?: number
}>()

const width = 720
const padX = 42
const padY = 18
const chartHeight = computed(() => props.height ?? 200)

const maxValue = computed(() => {
  const values = props.series.flatMap((item) => item.values)
  return Math.max(1, ...values)
})

function xFor(index: number): number {
  const count = Math.max(1, props.labels.length)
  if (count === 1) return width / 2
  return padX + (index / (count - 1)) * (width - padX * 2)
}

function yFor(value: number): number {
  const usable = chartHeight.value - padY * 2
  return chartHeight.value - padY - (value / maxValue.value) * usable
}

function polyline(values: number[]): string {
  return values
    .map((value, index) => `${xFor(index).toFixed(1)},${yFor(value).toFixed(1)}`)
    .join(' ')
}

const gridLines = computed(() => {
  const lines: Array<{ y: number; label: string }> = []
  for (let step = 0; step <= 4; step += 1) {
    const ratio = step / 4
    const value = maxValue.value * ratio
    lines.push({
      y: chartHeight.value - padY - ratio * (chartHeight.value - padY * 2),
      label: Number.isInteger(value) ? String(value) : value.toFixed(1),
    })
  }
  return lines
})

const firstLabel = computed(() => props.labels[0] ?? '')
const lastLabel = computed(() => props.labels[props.labels.length - 1] ?? '')
</script>

<template>
  <div class="metrics-chart">
    <div class="metrics-chart__legend">
      <span v-for="item in series" :key="item.name" class="metrics-chart__legend-item">
        <i :style="{ background: item.color }"></i>{{ item.name }}
      </span>
    </div>
    <svg
      v-if="labels.length"
      :viewBox="`0 0 ${width} ${chartHeight}`"
      class="metrics-chart__svg"
      role="img"
      aria-label="指标趋势图"
    >
      <g v-for="line in gridLines" :key="line.y">
        <line
          :x1="padX"
          :x2="width - padX"
          :y1="line.y"
          :y2="line.y"
          stroke="rgba(96, 165, 250, 0.14)"
          stroke-width="1"
        />
        <text :x="4" :y="line.y + 3" class="metrics-chart__axis">{{ line.label }}</text>
      </g>
      <polyline
        v-for="item in series"
        :key="item.name"
        :points="polyline(item.values)"
        fill="none"
        :stroke="item.color"
        stroke-width="2"
        stroke-linejoin="round"
        stroke-linecap="round"
      />
      <text :x="padX" :y="chartHeight - 2" class="metrics-chart__axis">{{ firstLabel }}</text>
      <text
        :x="width - padX"
        :y="chartHeight - 2"
        text-anchor="end"
        class="metrics-chart__axis"
      >
        {{ lastLabel }}
      </text>
    </svg>
    <p v-else class="muted" style="font-size: 13px; margin: 0">所选时间段暂无指标数据。</p>
  </div>
</template>

<style scoped>
.metrics-chart {
  width: 100%;
}

.metrics-chart__legend {
  display: flex;
  gap: 16px;
  flex-wrap: wrap;
  margin-bottom: 6px;
  font-size: 12px;
  color: var(--color-ink-muted);
}

.metrics-chart__legend-item {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.metrics-chart__legend-item i {
  width: 10px;
  height: 10px;
  border-radius: 2px;
  display: inline-block;
}

.metrics-chart__svg {
  width: 100%;
  height: auto;
  display: block;
}

.metrics-chart__axis {
  font-family: var(--font-mono);
  font-size: 10px;
  fill: #7e99c0;
}
</style>
