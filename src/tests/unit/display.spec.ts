import { describe, expect, it } from 'vitest'
import { distinctPathLabels, shortPath, skillTargetLabels } from '../../shared/display'

describe('recorded target path labels', () => {
  it('keeps ordinary paths short and adds distinguishing parent segments only for collisions', () => {
    const common=String.raw`\.agents\skills\check-types`
    const paths=[
      String.raw`D:\Fixtures\Workspace\Work\AgentDeck`+common,
      String.raw`D:\Fixtures\Workspace\Archive\AgentDeck`+common,
      String.raw`E:\Fixtures\Workspace\Work\AgentDeck`+common,
      String.raw`D:\sample\.codex\skills\check-types`,
    ]
    expect(shortPath(paths[0])).toBe(shortPath(paths[1]))
    const labels=distinctPathLabels(paths)
    expect(new Set(labels.values()).size).toBe(4)
    expect(labels.get(paths[0])).toContain('Work/AgentDeck/.agents/skills/check-types')
    expect(labels.get(paths[1])).toContain('Archive/AgentDeck/.agents/skills/check-types')
    expect(labels.get(paths[2])).toBe(shortPath(paths[2]))
    expect(labels.get(paths[3])).toBe(paths[3])
    expect([...labels.keys()]).toEqual(paths)
  })

  it('summarizes the actual Skill location without repeating its known filename', () => {
    const one=String.raw`D:\Fixtures\Workspaces\branch-1\AgentDeck\.agents\skills\check-types`
    const two=one.replace('branch-1','branch-2')
    const custom=String.raw`D:\Custom\custom-folder\different-name`
    const labels=skillTargetLabels([one,two,custom],'check-types')
    expect(labels.get(one)).toBe('D:/…/branch-1/AgentDeck/.agents/…')
    expect(labels.get(two)).toBe('D:/…/branch-2/AgentDeck/.agents/…')
    expect(labels.get(custom)).toBe(custom)
    const file=one+String.raw`\SKILL.md`
    expect(skillTargetLabels([file],'check-types',true).get(file)).not.toContain('SKILL.md')
  })

  it('retains the real identity when the same path is represented more than once', () => {
    const path=String.raw`\\?\D:\Fixtures\Workspace\Work\AgentDeck\.agents\skills\check-types`
    const equivalent=path.toLowerCase()
    const labels=distinctPathLabels([path,path,equivalent])
    expect(labels.size).toBe(2)
    expect(labels.get(path)?.toLowerCase()).toBe(labels.get(equivalent)?.toLowerCase())
    expect([...labels.keys()]).toEqual([path,equivalent])
  })
})
