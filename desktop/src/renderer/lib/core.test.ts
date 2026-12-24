import { describe, expect, it } from 'vitest'
import { liveCommand, mergeHistory, startProblem, CoreError } from './core'

describe('liveCommand', () => {
  it('maps the settings a running server can take at once', () => {
    expect(liveCommand('white-list', 'true')?.command).toBe('whitelist on')
    expect(liveCommand('white-list', 'false')?.command).toBe('whitelist off')
    expect(liveCommand('enforce-whitelist', 'true')?.command).toBe('whitelist reload')
    expect(liveCommand('difficulty', '2')?.command).toBe('difficulty normal')
    expect(liveCommand('difficulty', 'HARD')?.command).toBe('difficulty hard')
    expect(liveCommand('gamemode', 'creative')?.command).toBe('defaultgamemode creative')
    expect(liveCommand('gamemode', '3')?.command).toBe('defaultgamemode spectator')
    expect(liveCommand('motd', 'hi')).toBeNull()
  })
})

describe('startProblem', () => {
  it('reads the core start errors', () => {
    expect(startProblem(new CoreError('eula'))).toEqual({ kind: 'eula' })
    expect(startProblem(new CoreError('java:21:No Java 21 found'))).toEqual({ kind: 'java', major: 21, text: 'No Java 21 found' })
    expect(startProblem(new CoreError('port in use'))).toEqual({ kind: 'other', text: 'port in use' })
  })
})

describe('mergeHistory', () => {
  const lines = (...t: string[]) => t.map((text) => ({ level: 'info', text }))
  it('keeps the history when lines arrived before the page was opened', () => {
    expect(mergeHistory(lines('a', 'b', 'c'), lines('c'))).toEqual(lines('a', 'b', 'c'))
    expect(mergeHistory(lines('a', 'b'), lines('b', 'd'))).toEqual(lines('a', 'b', 'd'))
    expect(mergeHistory(lines('a'), lines('d'))).toEqual(lines('a', 'd'))
    expect(mergeHistory([], lines('d'))).toEqual(lines('d'))
  })
})
