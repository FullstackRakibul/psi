<script setup lang="ts">
import { computed } from 'vue'
import { marked } from 'marked'
import DOMPurify from 'dompurify'

const props = defineProps<{ text: string }>()
const html = computed(() => DOMPurify.sanitize(marked.parse(props.text, { async: false }) as string))
</script>

<template>
  <div class="md" v-html="html" />
</template>

<style scoped>
.md :deep(p) { margin: 6px 0; }
.md :deep(code) { background: var(--el); padding: 1px 5px; border-radius: 4px; font-size: 12.5px; }
.md :deep(pre) { background: var(--card); border: 1px solid var(--line); border-radius: 8px; padding: 10px; overflow: auto; }
.md :deep(pre code) { background: none; padding: 0; }
.md :deep(a) { color: var(--acc); }
.md :deep(ul), .md :deep(ol) { padding-left: 20px; margin: 6px 0; }
</style>
