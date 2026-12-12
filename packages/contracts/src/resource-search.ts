function fold(text: string): string {
  return text.normalize('NFKC').toLowerCase();
}

export function searchText(text: string): string {
  return fold(text).replace(/[^\p{L}\p{M}\p{N}]+/gu, ' ').trim();
}

export function prepareResourceQuery(input: string) {
  const literal = fold(input.trim().slice(0, 120));
  const phrase = searchText(literal);
  return { literal, phrase, words: phrase ? [...new Set(phrase.split(' '))] : [] };
}

export type ResourceQuery = ReturnType<typeof prepareResourceQuery>;

export function containsResourceQuery(query: ResourceQuery, normalized: string, original: string): boolean {
  if (!query.literal) return false;
  return query.words.length
    ? query.words.every(word => normalized.includes(word))
    : fold(original).includes(query.literal);
}

export function resourceNameRank(query: ResourceQuery, names: readonly string[]): number {
  let rank = 0;
  for (const name of names) {
    if (!name) continue;
    const normalized = searchText(name);
    if (!containsResourceQuery(query, normalized, name)) continue;
    if (query.phrase && query.phrase === normalized || query.literal === fold(name)) return 6;
    if (query.phrase && ` ${normalized} `.includes(` ${query.phrase} `)) rank = Math.max(rank, 5);
    else rank = Math.max(rank, 4);
  }
  return rank;
}
