import {
  containsResourceQuery, resourceNameRank, searchText, type Binding, type ResourceQuery, type SkillSearchResponse,
} from '@agentdeck/contracts';
import type { EntityFinding } from './resource-entities';

type IndexedHit = SkillSearchResponse['matches'][number];
export type ResourceSearchHit = { rank: number; label: string; snippet?: string };
type Field = [label: string, value: string | null | undefined];

function matchRecord(query: ResourceQuery, names: string[], fields: Field[], indexed?: IndexedHit): ResourceSearchHit | null {
  const nameRank = resourceNameRank(query, names);
  let hit: ResourceSearchHit | null = nameRank ? { rank: nameRank, label: '名称命中' } : null;
  if (!hit) {
    for (const [label, value] of fields) {
      if (!value || !containsResourceQuery(query, searchText(value), value)) continue;
      hit = { rank: 3, label };
      break;
    }
    if (!hit && query.words.length > 1) {
      const combined = [...names, ...fields.map(([, value]) => value ?? '')].join(' ');
      if (containsResourceQuery(query, searchText(combined), combined)) hit = { rank: 2, label: '多个字段命中' };
    }
  }
  const rank = indexed?.rank ?? 1;
  if (!indexed || hit && hit.rank >= rank) return hit;
  return {
    rank, label: indexed.field === 'name' ? '名称命中' : indexed.field === 'metadata' ? 'Skill 元数据命中'
      : indexed.field === 'body' ? '正文命中' : 'Skill 内容命中',
    snippet: indexed.snippet,
  };
}

const mcpTypes = {
  endpoint: '网络端点 endpoint',
  'local-entry': '本地入口 local-entry',
  package: '软件包 package',
};

export function searchBinding(query: ResourceQuery, binding: Binding, skills: string[], indexed?: IndexedHit): ResourceSearchHit | null {
  const service = binding.mcpService;
  return matchRecord(query, [binding.name, binding.displayName ?? '', binding.pluginId ?? ''], [
    ['说明命中', binding.description],
    ['插件市场命中', binding.marketplace],
    ['关联 Skill 命中', skills.join(' ')],
    ['MCP 类型命中', [service ? mcpTypes[service.kind] : '', binding.mcpTransport].filter(Boolean).join(' ')],
    ['MCP 软件包命中', service?.packageName],
    ['MCP 位置命中', service?.location],
    ['版本命中', binding.pluginVersion],
    ['项目命中', binding.classification?.projectName],
    ['标识命中', binding.nativeKey],
    ['路径命中', [binding.sourcePath, binding.discoveryPath, binding.classification?.evidencePath].filter(Boolean).join(' ')],
  ], indexed);
}

export function searchFinding(query: ResourceQuery, finding: EntityFinding, indexed?: IndexedHit): ResourceSearchHit | null {
  return matchRecord(query, [finding.name], [
    ['说明命中', finding.description],
    ['路径命中', finding.findingPath],
    ['扫描说明命中', finding.reason],
  ], indexed);
}
