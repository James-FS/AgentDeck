use super::*;
use std::{
    collections::{HashMap, HashSet},
    fs,
};

const IMPORT_DEPTH: usize = 4;
const MAX_RULES: usize = 256;

#[derive(Deserialize)]
struct RuleFrontmatter {
    paths: Option<Vec<String>>,
}

fn rule_paths(text: &str) -> std::result::Result<Option<Vec<String>>, ()> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next() != Some("---") {
        return Ok(None);
    }
    let header: Vec<_> = lines.by_ref().take_while(|line| *line != "---").collect();
    yaml_serde::from_str::<RuleFrontmatter>(&header.join("\n"))
        .map(|rule| rule.paths)
        .map_err(|_| ())
}

fn reference_paths(text: &str) -> Vec<(u32, String, bool)> {
    let mut fence: Option<char> = None;
    let mut references = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(mark) = trimmed.chars().next()
            && (trimmed.starts_with("```") || trimmed.starts_with("~~~"))
        {
            if fence == Some(mark) {
                fence = None;
            } else if fence.is_none() {
                fence = Some(mark);
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let mut remaining = line;
        let mut inline_code = 0;
        while !remaining.is_empty() {
            let first = remaining.chars().next().unwrap();
            if first == '`' {
                let length = remaining.bytes().take_while(|byte| *byte == b'`').count();
                if inline_code == length {
                    inline_code = 0;
                } else if inline_code == 0 {
                    inline_code = length;
                }
                remaining = &remaining[length..];
                continue;
            }
            if inline_code == 0
                && let Some(link) = remaining.strip_prefix("](")
                && let Some((target, tail)) = link.split_once(')')
            {
                references.push((index as u32 + 1, target.into(), false));
                remaining = tail;
                continue;
            }
            let position = line.len() - remaining.len();
            if inline_code == 0
                && first == '@'
                && line[..position]
                    .chars()
                    .next_back()
                    .is_none_or(char::is_whitespace)
            {
                let mut token = String::new();
                let mut chars = remaining[1..].chars().peekable();
                while let Some(character) = chars.next() {
                    if character.is_whitespace() {
                        break;
                    }
                    if character == '\\' && chars.peek() == Some(&' ') {
                        token.push(chars.next().unwrap());
                    } else {
                        token.push(character);
                    }
                }
                let token = token.trim_end_matches([',', ';', '.', ')']);
                if !token.is_empty() && !token.starts_with(['"', '\'']) {
                    references.push((index as u32 + 1, token.into(), true));
                }
            }
            remaining = &remaining[first.len_utf8()..];
        }
    }
    references
}

fn relative_import(parent: &Path, root: &Path, spelling: &str) -> Option<PathBuf> {
    let path = Path::new(spelling);
    if spelling.starts_with('~') || spelling.contains('\\') {
        return None;
    }
    let mut target = parent.to_owned();
    for part in path.components() {
        match part {
            Component::Normal(name) => target.push(name),
            Component::CurDir => (),
            Component::ParentDir if target != root => {
                target.pop();
            }
            _ => return None,
        }
    }
    Some(target)
}

struct Discovery<'a> {
    result: &'a mut Inspection,
    known: HashMap<PathBuf, usize>,
    expanded: HashSet<PathBuf>,
}

impl Discovery<'_> {
    fn candidate(
        &mut self,
        path: &Path,
        root: &Path,
        scope: InstructionScope,
        rule_base: Option<&Path>,
        target: Option<&str>,
        stack: &mut Vec<PathBuf>,
    ) -> Result<InstructionState> {
        let position = if let Some(position) = self.known.get(path) {
            let position = *position;
            if rule_base.is_some() || self.expanded.contains(path) {
                return Ok(self.result.scan.candidates[position].state);
            }
            position
        } else {
            let position = self.result.push(path, root, scope, None)?;
            self.known.insert(path.into(), position);
            position
        };
        let state = self.result.scan.candidates[position].state;
        let Some(id) = self.result.scan.candidates[position].id.clone() else {
            return Ok(state);
        };
        let (_, candidate) = self
            .result
            .files
            .iter()
            .find(|(key, _)| *key == id)
            .expect("readable candidate");
        let canonical = candidate.target.clone();
        let (file, _) = documents::open_scoped_file(path, Some(root), Some(&canonical))?;
        if super::super::file_id(&file)? != candidate.identity {
            return Err(IndexError::DocumentChanged);
        }
        let (bytes, prefix, modified) = sample(&file)?;
        if key(
            &path_text(path)?,
            &candidate.identity,
            bytes,
            &prefix,
            modified,
        )? != id
        {
            return Err(IndexError::DocumentChanged);
        }
        let text = String::from_utf8_lossy(&prefix);
        let conditional = |state| {
            matches!(
                state,
                InstructionState::Conditional
                    | InstructionState::ConditionMismatch
                    | InstructionState::ConditionMatch
            )
        };
        let state = if let Some(base) = rule_base {
            let evaluated = match rule_paths(&text) {
                Ok(None) => state,
                Ok(Some(patterns)) => {
                    match target.and_then(|target| Path::new(target).strip_prefix(base).ok()) {
                        Some(target)
                            if patterns.iter().any(|pattern| {
                                glob::Pattern::new(pattern).is_ok_and(|pattern| {
                                    pattern.matches_path_with(
                                        target,
                                        glob::MatchOptions {
                                            case_sensitive: true,
                                            require_literal_separator: true,
                                            require_literal_leading_dot: false,
                                        },
                                    )
                                })
                            }) =>
                        {
                            InstructionState::ConditionMatch
                        }
                        Some(_)
                            if patterns.iter().all(|pattern| {
                                !pattern.contains(['{', '}']) && glob::Pattern::new(pattern).is_ok()
                            }) =>
                        {
                            InstructionState::ConditionMismatch
                        }
                        _ => InstructionState::Conditional,
                    }
                }
                Err(()) => InstructionState::Conditional,
            };
            self.result.scan.candidates[position].state = evaluated;
            evaluated
        } else if conditional(state) {
            self.result.scan.candidates[position].state = InstructionState::Selected;
            self.result
                .scan
                .references
                .retain(|reference| reference.source != self.result.scan.candidates[position].path);
            InstructionState::Selected
        } else {
            state
        };
        if !conditional(state) {
            self.expanded.insert(canonical.clone());
        }
        stack.push(canonical);
        for (line, spelling, native) in reference_paths(&text) {
            let status = if !native {
                ReferenceState::MarkdownLink
            } else if conditional(state) {
                ReferenceState::ConditionalImport
            } else {
                self.import(path, root, scope, &spelling, stack)?
            };
            self.result.scan.references.push(InstructionReference {
                source: path_text(path)?,
                line,
                target: spelling,
                state: status,
            });
        }
        stack.pop();
        Ok(state)
    }

    fn import(
        &mut self,
        source: &Path,
        root: &Path,
        scope: InstructionScope,
        spelling: &str,
        stack: &mut Vec<PathBuf>,
    ) -> Result<ReferenceState> {
        let Some(path) = relative_import(source.parent().expect("document parent"), root, spelling)
        else {
            return Ok(ReferenceState::OutsideScope);
        };
        if !documents::is_markdown(&path) {
            return Ok(ReferenceState::Unsupported);
        }
        if stack.len() > IMPORT_DEPTH {
            return Ok(ReferenceState::DepthLimit);
        }
        let canonical = match documents::check_physical(&path)
            .and_then(|()| documents::canonical_local(&path))
        {
            Ok(path) if path.starts_with(root) => path,
            Err(IndexError::NotFound) => return Ok(ReferenceState::Missing),
            _ => return Ok(ReferenceState::OutsideScope),
        };
        if stack.contains(&canonical) {
            return Ok(ReferenceState::Cycle);
        }
        if !self.expanded.contains(&canonical) {
            match self.candidate(&path, root, scope, None, None, stack)? {
                InstructionState::Missing => return Ok(ReferenceState::Missing),
                InstructionState::OutsideScope => return Ok(ReferenceState::OutsideScope),
                InstructionState::Unreadable | InstructionState::PermissionDenied => {
                    return Ok(ReferenceState::Unsupported);
                }
                _ => (),
            }
        }
        Ok(ReferenceState::NativeImport)
    }

    fn rules(
        &mut self,
        path: &Path,
        root: &Path,
        scope: InstructionScope,
        base: &Path,
        target: Option<&str>,
    ) -> Result<()> {
        let resolved =
            match documents::check_physical(path).and_then(|()| documents::canonical_local(path)) {
                Ok(resolved) if resolved == path && resolved.starts_with(root) => resolved,
                Err(IndexError::NotFound) => return Ok(()),
                _ => {
                    self.result
                        .scan
                        .notes
                        .push(InstructionNote::ClaudeRulesUnavailable);
                    return Ok(());
                }
            };
        let mut dirs = vec![resolved];
        let mut rules = Vec::new();
        let mut inspected = 0;
        while let Some(directory) = dirs.pop() {
            let entries = match fs::read_dir(directory) {
                Ok(entries) => entries,
                Err(_) => {
                    self.result
                        .scan
                        .notes
                        .push(InstructionNote::ClaudeRulesUnavailable);
                    continue;
                }
            };
            for entry in entries {
                inspected += 1;
                if inspected > MAX_RULES {
                    self.result
                        .scan
                        .notes
                        .push(InstructionNote::ClaudeRulesUnavailable);
                    dirs.clear();
                    break;
                }
                let entry = entry?;
                let path = entry.path();
                if entry.file_type()?.is_dir()
                    && documents::canonical_local(&path).is_ok_and(|canonical| canonical == path)
                {
                    dirs.push(path);
                } else if documents::is_markdown(&path) {
                    rules.push(path);
                }
            }
        }
        rules.sort();
        for path in rules {
            self.candidate(&path, root, scope, Some(base), target, &mut Vec::new())?;
        }
        Ok(())
    }
}

pub(super) fn inspect(
    agent: &Agent,
    workspace: Option<&Workspace>,
    target: Option<&str>,
    result: &mut Inspection,
) -> Result<()> {
    let root = documents::local_path(Path::new(&agent.root))?;
    result.scan.notes.push(InstructionNote::ClaudeRuntime);
    let mut discover = Discovery {
        result,
        known: HashMap::new(),
        expanded: HashSet::new(),
    };
    discover.candidate(
        &root.join("CLAUDE.md"),
        &root,
        InstructionScope::Global,
        None,
        None,
        &mut Vec::new(),
    )?;
    discover.rules(
        &root.join("rules"),
        &root,
        InstructionScope::Global,
        Path::new(""),
        target,
    )?;
    let Some(workspace) = workspace else {
        return Ok(());
    };
    let target = target.filter(|path| !path.is_empty());
    if target.is_some_and(|path| {
        !Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    }) {
        return Err(IndexError::InvalidRoot);
    }
    let chain: Vec<_> = workspace
        .directory
        .ancestors()
        .take_while(|path| path.starts_with(&workspace.root))
        .collect();
    for directory in chain.into_iter().rev() {
        let scope = if directory == workspace.root {
            InstructionScope::Project
        } else {
            InstructionScope::Directory
        };
        for name in ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"] {
            discover.candidate(
                &directory.join(name),
                &workspace.root,
                scope,
                None,
                None,
                &mut Vec::new(),
            )?;
        }
        let base = directory
            .strip_prefix(&workspace.root)
            .expect("bounded directory chain");
        discover.rules(
            &directory.join(".claude/rules"),
            &workspace.root,
            scope,
            base,
            target,
        )?;
    }
    discover.result.scan.notes.dedup();
    Ok(())
}
