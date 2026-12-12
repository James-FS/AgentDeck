import { computed, type Ref } from 'vue';
import { prepareResourceQuery, type Binding, type ResourceReference, type SkillSearchResponse } from '@agentdeck/contracts';
import { deriveEntities, entityStatus, type EntityFinding, type ResourceEntity } from '../resource-entities';
import { defaultDisplayPolicy, isCacheOnlyRecord, type DisplayPolicy } from '../resource-visibility';
import { searchBinding, searchFinding, type ResourceSearchHit } from '../resource-search';
import { useAppStore } from '../store';
import { useUiStore } from '../ui-store';

type SearchOptions = {
  includeHidden: boolean;
  result: { query: string; matches: SkillSearchResponse['matches'] } | null;
};

export function useResourceRows(options: { global?: boolean; search?: Readonly<Ref<SearchOptions>> } = {}) {
  const store = useAppStore();
  const ui = useUiStore();
  // Global consumers (overview stats) ignore the library's client/scope filters;
  // the library itself reads them from the UI store's browsing state.
  const globalScope = options.global === true;
  const clientScoped = computed(() => {
    if (globalScope) return store.bindings;
    if (ui.libraryInstanceId) return store.bindings.filter(item => item.instanceId === ui.libraryInstanceId);
    if (!ui.libraryAgentId) return store.bindings;
    const instanceIds = new Set(store.instances.filter(instance => instance.agentId === ui.libraryAgentId).map(instance => instance.id));
    return store.bindings.filter(item => instanceIds.has(item.instanceId));
  });
  const scoped = computed(() => {
    if (globalScope) return clientScoped.value;
    // Project scope semantics: "all" keeps every record under the client filter;
    // "global-only" requires reliable user-global scope evidence — a null projectId
    // alone never counts as global. A specific project shows that project's records,
    // plus user-global records when "include global" stays checked.
    if (ui.libraryProjectScope === 'global-only') return clientScoped.value.filter(item => item.scope === 'user-global');
    if (ui.libraryProjectScope === 'project') {
      return clientScoped.value.filter(item =>
        (item.projectId !== null && item.projectId === ui.libraryProjectId)
        || (ui.libraryIncludeGlobal && item.scope === 'user-global'));
    }
    return clientScoped.value;
  });
  const scopedById = computed(() => new Map(scoped.value.map(binding => [binding.id, binding])));
  // Independent sources stay unbound and therefore only appear in the
  // all-clients + all-scope library; any narrower context excludes them.
  const independentExcluded = computed(() => !globalScope && (Boolean(ui.libraryInstanceId || ui.libraryAgentId) || ui.libraryProjectScope !== 'all'));
  const allFindings = computed<EntityFinding[]>(() => {
    const findings: EntityFinding[] = [];
    for (const source of store.catalog?.skillSources ?? []) {
      for (const finding of source.report?.findings ?? []) {
        if (finding.status !== 'recognized' && finding.status !== 'candidate') continue;
        findings.push({ sourceId: source.id, findingPath: finding.logicalPath, name: finding.name,
          description: finding.description, status: finding.status, reason: finding.reason,
          ...(finding.contentHash ? { contentHash: finding.contentHash } : {}), actualPath: finding.actualPath });
      }
    }
    return findings;
  });
  const independentFindings = computed(() => independentExcluded.value ? [] : allFindings.value);
  const query = computed(() => prepareResourceQuery(globalScope ? '' : ui.searchText));
  const childSkills = computed(() => {
    const namesByParent = new Map<string, string[]>();
    for (const binding of store.bindings) {
      if (binding.kind !== 'skill' || !binding.parentId) continue;
      const names = namesByParent.get(binding.parentId) ?? [];
      names.push(binding.name);
      if (binding.displayName && binding.displayName !== binding.name) names.push(binding.displayName);
      namesByParent.set(binding.parentId, names);
    }
    return namesByParent;
  });
  const indexedHits = computed(() => {
    const result = options.search?.value.result;
    return new Map(result?.query === ui.searchText.trim() ? result?.matches.map(match => [match.key, match]) : []);
  });
  const includeHidden = computed(() => options.search?.value.includeHidden === true);
  const allDisplay: DisplayPolicy = { showBuiltin: true, showCacheOnly: true };
  const displayPreferences = computed(() => store.resourcePreferences.display ?? defaultDisplayPolicy);
  const policy = computed<DisplayPolicy>(() => includeHidden.value ? allDisplay : ({
    ...displayPreferences.value,
    showBuiltin: displayPreferences.value.showBuiltin || !globalScope
      && (ui.sourceFilter.includes('group:builtin') || ui.sourceFilter.includes('builtin')),
  }));
  const collection = computed(() => deriveEntities({
    bindings: scoped.value, findings: independentFindings.value, policy: policy.value,
  }));
  // Full aggregation with both display switches on, used to map search hits onto
  // policy-hidden entities and to count what each switch would reveal.
  const unfilteredCollection = computed(() => deriveEntities({
    bindings: scoped.value, findings: independentFindings.value, policy: allDisplay,
  }));
  async function setDisplayPolicy(patch: Partial<DisplayPolicy>): Promise<void> {
    await store.mutatePreferences(current => ({ ...current, display: { ...(current.display ?? defaultDisplayPolicy), ...patch } }));
  }
  // Unique resources in the current context under the display policy, before search,
  // favorites and ordinary filters.
  const entities = computed(() => collection.value.entities);
  const hiddenCounts = computed(() => {
    let builtin = 0;
    let cacheOnly = 0;
    for (const entity of unfilteredCollection.value.entities) {
      // The two reasons can overlap on one entity (it then needs both switches);
      // each counter answers "what does enabling this switch reveal or still require".
      if (entity.builtin && !policy.value.showBuiltin) builtin += 1;
      if (entity.cacheOnly && !policy.value.showCacheOnly) cacheOnly += 1;
    }
    return { builtin, cacheOnly };
  });
  const stats = computed(() => {
    const visibleEntities = collection.value.entities;
    return {
      all: visibleEntities.length,
      skills: visibleEntities.filter(entity => entity.kind === 'skill').length,
      plugins: visibleEntities.filter(entity => entity.kind === 'plugin').length,
      mcps: visibleEntities.filter(entity => entity.kind === 'mcp').length,
      diagnostics: scoped.value.reduce((n, b) => n + b.diagnostics.length, 0) + store.instances.reduce((n, i) => n + i.diagnostics.length, 0),
    };
  });

  function entityFavoriteRefs(entity: ResourceEntity): ResourceReference[] {
    return [
      ...entity.visibleBindings.map((binding): ResourceReference => ({ kind: 'binding', bindingId: binding.id })),
      ...entity.findings.map((finding): ResourceReference => ({ kind: 'source', sourceId: finding.sourceId, findingPath: finding.findingPath })),
    ];
  }
  function isFavoriteEntity(entity: ResourceEntity): boolean {
    const refs = entity.visibleBindings.length || entity.findings.length ? entityFavoriteRefs(entity) : entity.bindings.map((binding): ResourceReference => ({ kind: 'binding', bindingId: binding.id }));
    return store.resourcePreferences.favorites.some(favorite =>
      refs.some(reference => JSON.stringify(reference) === JSON.stringify(favorite)));
  }
  async function toggleEntityFavorite(entity: ResourceEntity): Promise<void> {
    const refs = entityFavoriteRefs(entity);
    const favorited = refs.filter(reference => store.resourcePreferences.favorites.some(item => JSON.stringify(item) === JSON.stringify(reference)));
    if (favorited.length) {
      // Clear every currently known associated reference so the entity does not
      // immediately reappear as favorited through another binding.
      const remove = new Set(favorited.map(reference => JSON.stringify(reference)));
      await store.mutatePreferences(current => ({ ...current, favorites: current.favorites.filter(item => !remove.has(JSON.stringify(item))) }));
      return;
    }
    // Add one certain, stable real reference: a real binding when present, otherwise the finding reference.
    const reference: ResourceReference = entity.visibleBindings[0]
      ? { kind: 'binding', bindingId: entity.visibleBindings[0]!.id }
      : { kind: 'source', sourceId: entity.findings[0]!.sourceId, findingPath: entity.findings[0]!.findingPath };
    await store.mutatePreferences(current => ({ ...current, favorites: [...current.favorites, reference] }));
  }

  // Independent findings only answer the retained filters; the legacy scope/owner/
  // category/origin conditions left the runtime matching entirely.
  function findingMatchesFilters(finding: EntityFinding): boolean {
    if (ui.sourceFilter.length && !ui.sourceFilter.includes('independent') && !ui.sourceFilter.includes('group:local')
      && !(ui.sourceFilter.includes('authored') && store.resourcePreferences.authored?.some(ref =>
        ref.kind === 'source' && ref.sourceId === finding.sourceId && ref.findingPath === finding.findingPath))) return false;
    if (ui.configurationFilter.length && !ui.configurationFilter.includes('unknown')) return false;
    return true;
  }

  const recordFiltersActive = computed(() => Boolean(!globalScope && (ui.configurationFilter.length || ui.sourceFilter.length)));
  const bindingHit = (binding: Binding) => searchBinding(query.value, binding, childSkills.value.get(binding.id) ?? [],
    indexedHits.value.get(`binding:${binding.id}`));

  function matchesFilters(entity: ResourceEntity): boolean {
    if (!globalScope && ui.favoritesOnly && !isFavoriteEntity(entity)) return false;
    if (!recordFiltersActive.value) return true;
    return entity.visibleBindings.some(binding => ui.matchesRecordFilters(binding, scopedById.value))
      || entity.findings.some(findingMatchesFilters);
  }

  function matchEntity(entity: ResourceEntity, ignoreFilters = false): ResourceSearchHit | null {
    if (!ignoreFilters && !globalScope && ui.favoritesOnly && !isFavoriteEntity(entity)) return null;
    let best: ResourceSearchHit | null = null;
    for (const binding of entity.visibleBindings) {
      if (!ignoreFilters && recordFiltersActive.value && !ui.matchesRecordFilters(binding, scopedById.value)) continue;
      const hit = bindingHit(binding);
      if (hit && (!best || hit.rank > best.rank)) best = hit;
    }
    for (const finding of entity.findings) {
      if (!ignoreFilters && recordFiltersActive.value && !findingMatchesFilters(finding)) continue;
      const hit = searchFinding(query.value, finding, indexedHits.value.get(`source:${finding.sourceId}:${finding.findingPath}`));
      if (hit && (!best || hit.rank > best.rank)) best = hit;
    }
    return best;
  }

  const matched = computed(() => {
    const hits = new Map<string, ResourceSearchHit>();
    if (!query.value.literal) return { hits, rows: entities.value.filter(matchesFilters) };
    const rows = entities.value.filter(entity => {
      const hit = matchEntity(entity);
      if (hit) hits.set(entity.key, hit);
      return hit !== null;
    });
    rows.sort((left, right) => hits.get(right.key)!.rank - hits.get(left.key)!.rank);
    return { hits, rows };
  });
  const matching = computed(() => matched.value.rows);
  const searchHits = computed(() => matched.value.hits);
  const visible = computed(() => matching.value.filter(entity => ui.kindFilter === 'all' || entity.kind === ui.kindFilter));
  const tabCounts = computed(() => {
    const counts = { all: matching.value.length, skill: 0, plugin: 0, mcp: 0 };
    for (const entity of matching.value) counts[entity.kind] += 1;
    return counts;
  });

  const associatedBindingCount = computed(() => visible.value.reduce((total, entity) => total + entity.visibleBindings.length, 0));

  const hiddenMatches = computed(() => {
    const counts = { total: 0, builtin: 0, cacheOnly: 0 };
    if (policy.value.showBuiltin && policy.value.showCacheOnly) return counts;
    const visibleKeys = new Set(visible.value.map(entity => entity.key));
    for (const entity of unfilteredCollection.value.entities) {
      if (visibleKeys.has(entity.key) || ui.kindFilter !== 'all' && entity.kind !== ui.kindFilter) continue;
      if (query.value.literal ? !matchEntity(entity) : !matchesFilters(entity)) continue;
      const builtin = !policy.value.showBuiltin && entity.builtin;
      const cacheOnly = !policy.value.showCacheOnly && entity.visibleBindings.some(binding =>
        isCacheOnlyRecord(binding, scopedById.value) && ui.matchesRecordFilters(binding, scopedById.value)
        && (!query.value.literal || bindingHit(binding) !== null));
      if (builtin || cacheOnly) counts.total += 1;
      if (builtin) counts.builtin += 1;
      if (cacheOnly) counts.cacheOnly += 1;
    }
    return counts;
  });
  const hiddenSearchHitCount = computed(() => ui.searchText.trim() ? hiddenMatches.value.total : 0);
  const allEntities = computed(() => deriveEntities({ bindings: store.bindings, findings: allFindings.value, policy: allDisplay }).entities);
  const filteredSearchHitCount = computed(() => {
    if (!query.value.literal || !(recordFiltersActive.value || ui.favoritesOnly || ui.kindFilter !== 'all'
      || independentExcluded.value)) return 0;
    const inside = new Set(unfilteredCollection.value.entities.filter(entity =>
      (ui.kindFilter === 'all' || entity.kind === ui.kindFilter) && matchEntity(entity)).map(entity => entity.key));
    return allEntities.value.filter(entity => !inside.has(entity.key) && matchEntity(entity, true)).length;
  });

  function entityRepresentativeReference(entity: ResourceEntity): ResourceReference {
    return entity.visibleBindings[0]
      ? { kind: 'binding', bindingId: entity.visibleBindings[0]!.id }
      : { kind: 'source', sourceId: entity.findings[0]!.sourceId, findingPath: entity.findings[0]!.findingPath };
  }

  function canMarkAuthored(entity: ResourceEntity): boolean {
    return entity.kind !== 'mcp' && (entity.independentOnly || entity.visibleBindings.some(binding => binding.provenance?.kind === 'local'));
  }

  function isAuthoredEntity(entity: ResourceEntity): boolean {
    const keys = new Set(entityFavoriteRefs(entity).map(reference => JSON.stringify(reference)));
    return store.resourcePreferences.authored?.some(reference => keys.has(JSON.stringify(reference))) ?? false;
  }

  async function toggleAuthored(entity: ResourceEntity): Promise<void> {
    const refs = entityFavoriteRefs(entity);
    const keys = new Set(refs.map(reference => JSON.stringify(reference)));
    const binding = entity.visibleBindings.find(item => item.provenance?.kind === 'local');
    const finding = entity.findings[0];
    const reference: ResourceReference | null = binding ? { kind: 'binding', bindingId: binding.id }
      : finding ? { kind: 'source', sourceId: finding.sourceId, findingPath: finding.findingPath } : null;
    if (!reference || !canMarkAuthored(entity)) return;
    await store.mutatePreferences(current => {
      const authored = current.authored ?? [];
      const next = authored.filter(item => !keys.has(JSON.stringify(item)));
      return { ...current, authored: next.length < authored.length ? next : [...authored, reference].slice(-500) };
    });
  }

  return {
    scoped, scopedById, independentFindings, independentExcluded, policy, displayPreferences, entities, visible, stats, tabCounts, hiddenCounts, hiddenMatches,
    unfilteredCollection, setDisplayPolicy, hiddenSearchHitCount, filteredSearchHitCount, searchHits,
    associatedBindingCount, isFavoriteEntity, toggleEntityFavorite, entityFavoriteRefs,
    entityRepresentativeReference, entityStatus, canMarkAuthored, isAuthoredEntity, toggleAuthored,
  };
}
