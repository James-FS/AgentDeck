<script setup lang="ts">
import { computed } from 'vue'
import MarkdownIt from 'markdown-it'

const { text } = defineProps<{ text: string }>()
const markdown = new MarkdownIt({ html: false })
// Keep link labels and image alternatives as text. Document resources are never fetched.
markdown.renderer.rules.link_open = () => '<span class="markdown-link">'
markdown.renderer.rules.link_close = () => '</span>'
markdown.renderer.rules.image = (tokens, index) =>
  markdown.utils.escapeHtml(tokens[index].content)
const rendered = computed(() => markdown.render(text.replace(/^\uFEFF/, '')))
</script>

<template>
  <div class="markdown-preview" v-html="rendered"/>
</template>

<style scoped>
.markdown-preview { min-width: 0; color: var(--ink); font-size: var(--body); line-height: 1.7; overflow-wrap: anywhere }
.markdown-preview :deep(p) { color: var(--ink) }
.markdown-preview :deep(:first-child) { margin-top: 0 }
.markdown-preview :deep(h1), .markdown-preview :deep(h2) { margin-block: var(--s-4) var(--s-2); font-size: var(--title); font-weight: 600 }
.markdown-preview :deep(h3), .markdown-preview :deep(h4), .markdown-preview :deep(h5), .markdown-preview :deep(h6) { margin-block: var(--s-3) var(--s-2); font-size: var(--body); font-weight: 600 }
.markdown-preview :deep(p), .markdown-preview :deep(ul), .markdown-preview :deep(ol) { margin-block: var(--s-2) }
.markdown-preview :deep(ul), .markdown-preview :deep(ol) { padding-inline-start: var(--s-5); list-style: revert }
.markdown-preview :deep(pre) { overflow: auto; padding: var(--s-3); background: var(--panel); border-radius: var(--r-sm) }
.markdown-preview :deep(:not(pre) > code) { background: var(--panel); padding: 1px 4px; border-radius: var(--r-xs) }
.markdown-preview :deep(code) { font: var(--meta)/1.55 Consolas, monospace }
.markdown-preview :deep(blockquote) { margin-block: var(--s-2); padding-inline-start: var(--s-3); border-inline-start: 2px solid var(--line-strong); color: var(--quiet) }
.markdown-preview :deep(table) { display: block; max-width: 100%; overflow: auto }
.markdown-preview :deep(td), .markdown-preview :deep(th) { border-bottom: 1px solid var(--line); padding: var(--s-1) var(--s-2) }
.markdown-preview :deep(.markdown-link) { text-decoration: underline dotted; text-underline-offset: 3px }
</style>
