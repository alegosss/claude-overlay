// Claude overlay module:
// - sends the 5-hour and weekly limits (Desktop and the VS Code extension do
//   not run a status line command, but every session raises `session.measure`)
// - marks a session as Remote Control once a message arrives over the bridge.
import type { Register } from 'claude-code'

type Limit = { kind: string; percentUsed: number; resetsAt?: string }

let lastSent = ''

async function send($: any, limits: readonly Limit[]): Promise<void> {
  const rl: Record<string, { used_percentage: number; resets_at: number }> = {}
  for (const l of limits) {
    if (l.kind !== 'five_hour' && l.kind !== 'seven_day') continue
    const at = l.resetsAt ? Math.floor(Date.parse(l.resetsAt) / 1000) : 0
    rl[l.kind] = { used_percentage: l.percentUsed, resets_at: at }
  }
  if (Object.keys(rl).length === 0) return
  const body = JSON.stringify({ rate_limits: rl })
  if (body === lastSent) return
  lastSent = body
  await $.process.run([`${$.plugin.root}/bin/claude-overlay-hook.exe`, 'limits'], {
    stdin: body,
    timeoutMs: 3000,
  })
}

async function markRemote($: any): Promise<void> {
  const body = JSON.stringify({ session_id: await $.session.id(), cwd: await $.session.cwd() })
  await $.process.run([`${$.plugin.root}/bin/claude-overlay-hook.exe`, 'remote'], { stdin: body, timeoutMs: 3000 })
}

let remoteSent = false

export const register: Register = on => {
  // Never holds up the prompt: the mark is sent in the background.
  on('prompt.submit', ($, e, next) => {
    if (!remoteSent && e.origin?.kind === 'bridge') {
      remoteSent = true
      markRemote($).catch(() => {})
    }
    return next(e)
  }).catch(($, e, next) => (next.called ? undefined : next(e)))

  on('session.measure', async ($, e, next) => {
    const r = await next(e)
    if (e.changed.includes('rateLimits')) await send($, e.rateLimits).catch(() => {})
    return r
  })

  on('session.start', async ($, e, next) => {
    const r = await next(e)
    // Show the session in the overlay at once, also after /reload-plugins.
    try {
      const body = JSON.stringify({ session_id: await $.session.id(), cwd: await $.session.cwd() })
      await $.process.run([`${$.plugin.root}/bin/claude-overlay-hook.exe`, 'hello'], { stdin: body, timeoutMs: 3000 })
    } catch {}
    try {
      const u = await $.session.usage()
      await send($, u.rateLimits)
    } catch {}
    return r
  })
}
