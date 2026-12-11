import type { Register } from 'claude-code'

// Agent HUD's Claude Code plugin. ClaudeChannel::prepare_plugin substitutes a JSON-escaped absolute path.
// This is a hooks module: no Node imports, no new Claude process, no CLI -p.
const CHANNEL = __AGENT_HUD_CHANNEL_JSON__
const POLL_MS = 1000
const CHECK_IN_EVERY = 5
// What the channel's files carry: 3 adds a model, a thinking level and a
// slash command to a message, and the session's commands (`commands/<id>.json`).
// Only a session in a terminal (a background job's too) runs a command a
// plugin asks for: the Claude app queues it behind the person's next action,
// so a session there checks in as 2, words only.
const CHANNEL_VERSION = 3
const WORDS_ONLY = 2
// A command that has not run by then is given up, so the next message is not held.
const COMMAND_MS = 60_000
// Commands that open a picker when given nothing: in a background session
// nobody answers it, and every later message waits behind it.
const PICKERS = ['model', 'effort']

type Prompt = Record<string, unknown>

export const register: Register = on => {
  // Whether the main loop runs a turn now. A message waits in the channel
  // folder until it does not, and goes in one per turn: until then it can still
  // be withdrawn, and a person's own prompt typed meanwhile goes first
  // (agent-hud-open #145). A reload starts idle again.
  let running = false
  // Whether a model switch now is one a message asked for: Claude Code then
  // asks no one whether to give up the cached conversation, as nobody is
  // there to answer in a background session.
  let switching = false
  try {
    on('turn.start', async ($, e, next) => {
      if (e.agentId === undefined) running = true
      return next(e)
    })
    // Answered, interrupted, refused or ended by an API error: idle all the same.
    on('turn.complete', async ($, e, next) => {
      if (e.agentId === undefined) running = false
      return next(e)
    })
  } catch {
    // A Claude Code without turn events: messages go in at once, as before.
  }
  try {
    on('classic.PreModelSwitch', async ($, e, next) => {
      if (!switching) return next(e)
      return { permissionDecision: 'allow' }
    })
  } catch {
    // A Claude Code without it never asks.
  }
  on('session.start', async ($, e, next) => {
    const started = await next(e)
    const { version } = await $.session.version()
    let checking = false
    let ticks = 0
    let last = ''
    // Claude Code keeps `/model` and `/effort` as the person's choice for new
    // sessions too; a message changes only its own session, so what the
    // user's settings held before is put back.
    const settingsFile = async () => {
      const folder = await $.env.get('CLAUDE_CONFIG_DIR')
      if (folder) return `${folder}/settings.json`
      const home = await $.env.get('HOME')
      return home ? `${home}/.claude/settings.json` : undefined
    }
    const readSettings = async (file: string | undefined) => {
      if (file === undefined || !(await $.fs.exists(file))) return undefined
      try { return JSON.parse(await $.fs.read(file)) as Record<string, any> } catch { return undefined }
    }
    const putBack = async (file: string | undefined, before: Record<string, any> | undefined, model: boolean, effort: boolean) => {
      const after = await readSettings(file)
      if (file === undefined || before === undefined || after === undefined) return
      let changed = false
      if (model && after.model !== before.model) {
        if (before.model === undefined) delete after.model
        else after.model = before.model
        changed = true
      }
      const models = after.modelSettings
      if (effort && models && typeof models === 'object') {
        for (const [id, row] of Object.entries(models as Record<string, any>)) {
          const was = before.modelSettings?.[id]?.effortLevel
          if (!row || typeof row !== 'object' || row.effortLevel === was) continue
          if (was === undefined) delete row.effortLevel
          else row.effortLevel = was
          changed = true
        }
      }
      if (changed) await $.fs.write(file, JSON.stringify(after, null, 2) + '\n')
    }
    // Runs what a message names before its words: its model, its thinking
    // level, or the slash command it is. Rejects with why one was refused.
    const run = (args: { command: string, args?: string }) => {
      let timer: { cancel: () => void } | undefined
      const late = new Promise<never>((_, reject) => {
        timer = $.clock.after(COMMAND_MS, () => reject(new Error(`/${args.command} did not run; run it in Claude`)))
      })
      return Promise.race([$.command.run(args), late]).finally(() => timer?.cancel())
    }
    const inTerminal = async () => {
      try { return (await $.session.surfaces()).includes('terminal') } catch { return false }
    }
    const commands = async (prompt: Prompt) => {
      const model = typeof prompt.model === 'string' ? prompt.model.trim() : ''
      const effort = typeof prompt.effort === 'string' ? prompt.effort.trim() : ''
      const command = prompt.command as { name?: unknown, args?: unknown } | undefined
      const name = typeof command?.name === 'string' ? command.name.trim() : ''
      const args = typeof command?.args === 'string' ? command.args.trim() : ''
      if (PICKERS.includes(name) && args === '') throw new Error(`/${name} opens a picker; run it in Claude`)
      if (!model && !effort && !name) return undefined
      if (!(await inTerminal())) throw new Error('This Claude session runs commands only in Claude itself')
      const file = await settingsFile()
      const before = await readSettings(file)
      try {
        if (model) {
          switching = true
          try { await run({ command: 'model', args: model }) } finally { switching = false }
        }
        if (effort) await run({ command: 'effort', args: effort })
        if (!name) return undefined
        if (name === 'model') switching = true
        try { return await run({ command: name, args }) } finally { switching = false }
      } finally {
        try { await putBack(file, before, Boolean(model) || name === 'model', Boolean(effort) || name === 'effort') } catch {}
      }
    }
    // The slash commands the person can run here, for Agent HUD to offer.
    const listCommands = async (id: string) => {
      try {
        const list = (await $.command.list()).map(c => ({ name: c.name, description: c.description, source: c.source }))
        await $.fs.write(`${CHANNEL}/commands/${id}.json`, JSON.stringify({ at: await $.clock.now(), commands: list }))
      } catch {}
    }
    $.clock.every(POLL_MS, () => {
      if (checking) return
      checking = true
      void (async () => {
        try {
          // /clear and resume can change identity without another session.start.
          const id = await $.session.id()
          if (ticks++ % CHECK_IN_EVERY === 0 || id !== last) {
            const runs = await inTerminal()
            if (id !== last && runs) await listCommands(id)
            last = id
            await $.fs.write(`${CHANNEL}/sessions/${id}.json`, JSON.stringify({ at: await $.clock.now(), version, channelVersion: runs ? CHANNEL_VERSION : WORDS_ONLY }))
          }
          const folder = `${CHANNEL}/prompts/${id}`
          if (!(await $.fs.exists(folder))) return
          const entries = (await $.fs.list(folder)).filter(entry => entry.kind === 'file' && entry.name.endsWith('.json'))
          const pending: { path: string, cancel: string, prompt: Prompt }[] = []
          for (const entry of entries) {
            const path = `${folder}/${entry.name}`
            const prompt = JSON.parse(await $.fs.read(path))
            if (typeof prompt.text !== 'string' || prompt.takenAt !== undefined || prompt.cancelledAt !== undefined || prompt.expiredAt !== undefined) continue
            pending.push({ path, cancel: path.slice(0, -5) + '.cancel', prompt })
          }
          pending.sort((a, b) => Number(a.prompt.at) - Number(b.prompt.at) || String(a.prompt.id).localeCompare(String(b.prompt.id)))
          for (const { path, cancel, prompt } of pending) {
            const now = await $.clock.now()
            // Withdrawals and expiries are answered while a turn runs too.
            if (await $.fs.exists(cancel)) {
              await $.fs.write(path, JSON.stringify({ cancelledAt: now }))
              continue
            }
            if (typeof prompt.expiresAt === 'number' && prompt.expiresAt <= now) {
              await $.fs.write(path, JSON.stringify({ expiredAt: now }))
              continue
            }
            // Held: nothing has taken it, so it can still be withdrawn.
            if (running) continue
            const takenAt = now
            // Claim before submit, so reloads never submit a prompt twice.
            await $.fs.write(path, JSON.stringify({ takenAt }))
            const became = async (what: Record<string, unknown>) => {
              try { await $.fs.write(path, JSON.stringify({ takenAt, ...what })) } catch {}
            }
            // A cancellation crossing the claim is acknowledged if submit has not
            // begun; after submit the service truthfully refuses to promise withdrawal.
            if (await $.fs.exists(cancel)) { await became({ cancelledAt: await $.clock.now() }); continue }
            // Its turn begins now: the next message waits for it to end.
            running = true
            const text = String(prompt.text)
            // Never await a prompt: check-ins must stay alive.
            void (async () => {
              let ran: { text?: string, context?: readonly string[] } | undefined
              try {
                ran = await commands(prompt)
              } catch (error) {
                running = false
                return became({ refused: String(error instanceof Error ? error.message : error) })
              }
              // A command alone: no words follow, and the session is idle again
              // unless the command began a turn of its own.
              if (prompt.command !== undefined) {
                running = false
                const output = [ran?.text, ...(ran?.context ?? [])].filter(Boolean).join('\n\n')
                return became({ startedAt: await $.clock.now(), ...(output ? { output: output.slice(0, 20000) } : {}) })
              }
              if (text.trim() === '') {
                running = false
                return became({ startedAt: await $.clock.now() })
              }
              try {
                const result = prompt.asUser === true
                  ? await $.prompt.submit({ text, asUser: true })
                  : await $.prompt.submit({ text })
                const dropped = (result as { drop?: unknown }).drop
                // Dropped, no turn began: the next message need not wait.
                if (dropped !== undefined) running = false
                await became(dropped === undefined ? { startedAt: await $.clock.now() } : { refused: String(dropped) })
              } catch (error) {
                running = false
                await became({ refused: String(error) })
              }
            })()
          }
        } catch {
          // One failed pass retries on the next clock; expired check-in hides reachability.
        } finally { checking = false }
      })()
    })
    return started
  })
  on('session.end', async ($, e, next) => {
    try { await $.fs.write(`${CHANNEL}/sessions/${e.sessionId}.json`, JSON.stringify({ ended: await $.clock.now() })) } catch {}
    return next(e)
  })
}
