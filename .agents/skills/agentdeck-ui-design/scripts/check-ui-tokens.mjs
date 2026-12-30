#!/usr/bin/env node
// Zero-dependency static checker for AgentDeck UI token & control hygiene.
// Usage:
//   node .agents/skills/agentdeck-ui-design/scripts/check-ui-tokens.mjs [--root <repo-or-work-copy>] [--report]
//
// Inline exemption (requires a non-empty reason):
//   /* ui-token-ignore: Windows 11 native close button color */

import { readdir, readFile } from 'node:fs/promises'
import { join, relative, resolve } from 'node:path'

const args = process.argv.slice(2)
const reportOnly = args.includes('--report')
const rootIndex = args.indexOf('--root')
const repoRoot = rootIndex >= 0 && args[rootIndex + 1]
  ? resolve(args[rootIndex + 1])
  : resolve(import.meta.dirname, '../../../..')

const scanDirs = ['src/app', 'src/shared', 'src/features'].map(d => join(repoRoot, d))
const allowedRadii = new Set(['0', '4', '8', '10', '12', '999'])
const ignoreMarker = /ui-token-ignore:\s*\S+/

// Known shared/shell selectors permitted inside style.css glass discrete-controls list.
const allowedGlassControlSelectors = new Set([
  '.control',
  '.toolbar-button:not(.ghost)',
  'button.primary',
  '.resource-tools > button',
  '.pref-group button',
  '.shell dialog .close-btn',
])

const findings = []

function add(rule, file, line, snippet, fix) {
  findings.push({
    rule,
    file: relative(repoRoot, file).replaceAll('\\', '/'),
    line,
    snippet: snippet.trim().slice(0, 120),
    fix,
  })
}

async function walk(dir) {
  const out = []
  let entries
  try {
    entries = await readdir(dir, { withFileTypes: true })
  } catch {
    return out
  }
  for (const entry of entries) {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) out.push(...await walk(full))
    else if (/\.(vue|css)$/.test(entry.name)) out.push(full)
  }
  return out
}

function lineNumberAt(text, index) {
  let line = 1
  for (let i = 0; i < index; i++) {
    if (text.charCodeAt(i) === 10) line++
  }
  return line
}

function extractStyleBlocks(text, isCssFile) {
  if (isCssFile) return [{ content: text, baseLine: 1 }]
  const blocks = []
  const re = /<style\b[^>]*>([\s\S]*?)<\/style>/gi
  let match
  while ((match = re.exec(text)) !== null) {
    const contentStart = match.index + match[0].indexOf('>') + 1
    blocks.push({ content: match[1], baseLine: lineNumberAt(text, contentStart) })
  }
  return blocks
}

function extractBalancedParens(text, openIndex) {
  let depth = 0
  for (let i = openIndex; i < text.length; i++) {
    if (text[i] === '(') depth++
    else if (text[i] === ')') {
      depth--
      if (depth === 0) return text.slice(openIndex + 1, i)
    }
  }
  return null
}

function checkGlassPrivateSelectors(file, content) {
  const marker = '/* Only discrete controls get a raised surface.'
  const start = content.indexOf(marker)
  if (start < 0) return
  const openBrace = content.indexOf('{', start)
  if (openBrace < 0) return
  const isOffset = content.indexOf(':is(', start)
  if (isOffset < 0 || isOffset > openBrace) return
  const listContent = extractBalancedParens(content, isOffset + 3)
  if (listContent === null) return
  const listStart = isOffset + 4
  const selectors = listContent.split(',')
  let cursor = listStart
  for (const raw of selectors) {
    const sel = raw.trim()
    const pos = content.indexOf(raw, cursor)
    if (pos >= 0) cursor = pos + raw.length
    if (!sel || allowedGlassControlSelectors.has(sel)) continue
    if (ignoreMarker.test(raw)) continue
    add(
      'glass-private-selector',
      file,
      lineNumberAt(content, pos >= 0 ? pos : listStart),
      sel,
      'Give the discrete button/summary the shared `.control` class instead of appending page-private selectors to style.css.',
    )
  }
}

for (const dir of scanDirs) {
  for (const file of await walk(dir)) {
    const text = await readFile(file, 'utf8')
    const isStyleCss = relative(repoRoot, file).replaceAll('\\', '/') === 'src/shared/style.css'
    const isCss = file.endsWith('.css')

    if (!isCss) {
      // Check non-interactive click handlers in Vue templates
      const lines = text.split(/\r?\n/)
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i]
        if (ignoreMarker.test(line)) continue
        if (/<(div|span)\b[^>]*@click\b/.test(line)) {
          add(
            'click-on-non-interactive',
            file,
            i + 1,
            line,
            'Use <button type="button"> for actions or <a>/<RouterLink> for navigation.',
          )
        }
      }
    }

    if (isStyleCss) {
      checkGlassPrivateSelectors(file, text)
    }

    for (const block of extractStyleBlocks(text, isCss)) {
      const lines = block.content.split(/\r?\n/)
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i]
        const lineNo = block.baseLine + i
        if (ignoreMarker.test(line)) continue
        if (line.trimStart().startsWith('/*')) continue

        if (/transition\s*:\s*all\b/.test(line)) {
          add(
            'transition-all',
            file,
            lineNo,
            line,
            'List explicit properties (e.g. background-color, border-color, color, transform, opacity).',
          )
        }

        if (!isStyleCss) {
          if (/#[0-9a-fA-F]{3,8}\b/.test(line)) {
            add(
              'raw-hex',
              file,
              lineNo,
              line,
              'Replace raw hex with a semantic token from src/shared/style.css (or add `/* ui-token-ignore: <reason> */` for intentional native colors).',
            )
          }
          if (/font-size\s*:\s*\d+(?:\.\d+)?px\b/.test(line)) {
            add(
              'raw-font-size',
              file,
              lineNo,
              line,
              'Use typography tokens (--small 12px, --meta 13px, --body 14px, --title 18px, --kpi 22px, --hero 48px) from src/shared/style.css.',
            )
          }
        }

        const radiusRe = /border-radius\s*:\s*([^;}\n]+)/g
        let m
        while ((m = radiusRe.exec(line)) !== null) {
          // Strip concentric radius math like calc(var(--r-sm) - 2px) so token-derived corners pass.
          const val = m[1].replace(/calc\(\s*var\(--r-[a-z-]+\)\s*[-+]\s*\d+(?:\.\d+)?px\s*\)/g, '')
          const pxRe = /\b(\d+(?:\.\d+)?)px\b/g
          let pm
          const bad = new Set()
          while ((pm = pxRe.exec(val)) !== null) {
            if (!allowedRadii.has(pm[1])) bad.add(pm[1])
          }
          if (bad.size > 0) {
            add(
              'raw-radius',
              file,
              lineNo,
              line,
              'Use radius tokens (--r-xs 4px, --r-sm 8px, --r-md 10px, --r-lg 12px, --r-pill 999px) from src/shared/style.css.',
            )
          }
        }
      }
    }
  }
}

const byRule = new Map()
for (const f of findings) byRule.set(f.rule, (byRule.get(f.rule) ?? 0) + 1)

if (findings.length === 0) {
  console.log(`check-ui-tokens: PASS (0 findings) in ${repoRoot}`)
  process.exit(0)
}

console.log(`check-ui-tokens: ${findings.length} finding(s) in ${repoRoot}`)
for (const [rule, count] of [...byRule.entries()].sort()) {
  console.log(`  - ${rule}: ${count}`)
}
console.log('')
for (const f of findings) {
  console.log(`[${f.rule}] ${f.file}:${f.line}`)
  console.log(`  ${f.snippet}`)
  console.log(`  fix: ${f.fix}`)
}

process.exit(reportOnly ? 0 : 1)
