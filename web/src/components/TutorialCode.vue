<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'

const props = defineProps<{
  label: string
  code: string
}>()

const copied = ref(false)
let timer: number | undefined

async function copy(): Promise<void> {
  if (typeof navigator === 'undefined' || !navigator.clipboard) return
  try {
    await navigator.clipboard.writeText(props.code)
    copied.value = true
    window.clearTimeout(timer)
    timer = window.setTimeout(() => {
      copied.value = false
    }, 1800)
  } catch {
    // Clipboard access may be denied; keep the UI unchanged.
  }
}

onBeforeUnmount(() => {
  window.clearTimeout(timer)
})
</script>

<template>
  <div class="tut-code">
    <div class="tut-code__head">
      <span>{{ label }}</span>
      <button type="button" class="tut-copy" @click="copy">
        {{ copied ? '已复制' : '复制' }}
      </button>
    </div>
    <pre><code>{{ code }}</code></pre>
  </div>
</template>
