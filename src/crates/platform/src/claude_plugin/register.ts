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
// A prompt whose submit neither settles nor starts a turn by then is stuck in
// Claude's queue (seen in Claude desktop preview/warm sessions resumed via deep
// link). Pause check-ins until the session wakes up so Agent HUD stops calling
// it reachable and surfaces queued messages instead of holding them silently.
const SUBMIT_MS = 15_000
// Commands that open a picker when given nothing: in a background session
// nobody answers it, and every later message waits behind it.
const PICKERS = ['model', 'effort']

type Prompt = Record<string, unknown>
type Op = {
  gen: number
  sessionId: string
  phase: 'preparing' | 'ready' | 'submitting' | 'awaitingTurn'
  turnSeen: boolean
  switchingModel?: string
  timer?: { cancel: () => void }
  resume?: () => void
}

export const register: Register = on => {
  // Main-loop turn state (`turnActive`) and the plugin's own in-flight
  // submission (`inFlight`) are tracked separately, tagged by session
  // `generation`, so a late drop/error or a /clear session switch cannot
  // clobber a newer turn or submit an old prompt into a new session.
  // A message waits in the channel folder until idle, and goes in one per
  // turn: until then it can still be withdrawn, and a person's own prompt
  // typed meanwhile goes first (agent-hud-open #145). A reload starts idle again.
  let hasTurnEvents = false
  let turnActive = false
  let pendingTurnStarts = 0
  let activeTurnId: string | undefined
  let sessionId = ''
  let idSeq = 0
  let syncedSeq = 0
  let turnChain: Promise<unknown> = Promise.resolve()
  // Maps known turnIds to the generation that started them so stale
  // turn.complete events from an earlier session cannot unlock a newer one.
  const turnOwners = new Map<string, number>()
  let stalled = false
  let needCheckIn = false
  let generation = 0
  let inFlight: Op | null = null
  let switchingOp: Op | null = null
  const isBusy = () => turnActive || pendingTurnStarts > 0
  const enqueueTurnEvent = <T>(fn: () => Promise<T>): Promise<T> => {
    const next = turnChain.then(fn, fn)
    turnChain = next
    return next
  }
  const clearTimer = (op: Op) => {
    op.timer?.cancel()
    op.timer = undefined
  }
  const wake = () => {
    if (!stalled) return
    stalled = false
    needCheckIn = true
  }
  const resumeReady = () => {
    if (!isBusy() && inFlight && inFlight.gen === generation && inFlight.phase === 'ready') {
      const resume = inFlight.resume
      inFlight.resume = undefined
      resume?.()
    }
  }
  const resetSession = () => {
    generation++
    if (inFlight) clearTimer(inFlight)
    inFlight = null
    switchingOp = null
    turnActive = false
    activeTurnId = undefined
    stalled = false
    needCheckIn = true
  }
  const syncSession = (id: string) => {
    if (sessionId !== '' && id !== sessionId) resetSession()
    sessionId = id
  }
  // Reads session id for polls: discard if a newer query already synced so a
  // delayed poll can never roll back a newer session switch.
  const readSessionForPoll = async (getId: () => Promise<string>) => {
    const seq = ++idSeq
    const id = await getId()
    if (seq < syncedSeq) return null
    syncedSeq = seq
    syncSession(id)
    return { id, gen: generation }
  }
  // Validates a turn lifecycle event after its async id() check without letting
  // a same-session poll drop the event, while rejecting cross-generation events.
  const validEvent = (seq: number, startGen: number, startSession: string, id: string) => {
    if (seq >= syncedSeq) {
      syncedSeq = seq
      syncSession(id)
      return true
    }
    if (generation === startGen && id === sessionId) return true
    if (id !== startSession && id === sessionId && generation === startGen + 1) return true
    return false
  }
  const recordTurnOwner = (turnId: string, gen: number, staleOnly = false) => {
    const prev = turnOwners.get(turnId)
    if (staleOnly && prev !== undefined && prev > gen) return
    turnOwners.delete(turnId)
    turnOwners.set(turnId, gen)
    if (turnOwners.size > 64) {
      const oldest = turnOwners.keys().next().value
      if (oldest !== undefined) turnOwners.delete(oldest)
    }
  }
  try {
    on('turn.start', async ($, e, next) => {
      if (e.agentId === undefined) {
        pendingTurnStarts++
        const startGen = generation
        const startSession = sessionId
        const seq = ++idSeq
        await enqueueTurnEvent(async () => {
          try {
            const turnId = typeof e.turnId === 'string' ? e.turnId : undefined
            let id: string | undefined
            try { id = await $.session.id() } catch {}
            const stale = id === undefined ? generation !== startGen : !validEvent(seq, startGen, startSession, id)
            if (stale) {
              if (turnId !== undefined) recordTurnOwner(turnId, startGen, true)
              return
            }
            turnActive = true
            activeTurnId = turnId
            if (activeTurnId !== undefined) recordTurnOwner(activeTurnId, generation)
            if (inFlight && inFlight.gen === generation) {
              if (inFlight.phase === 'submitting') {
                clearTimer(inFlight)
                if (stalled) { inFlight = null; wake() } else { inFlight.turnSeen = true }
              } else if (inFlight.phase === 'awaitingTurn') {
                inFlight = null
                wake()
              }
            } else {
              wake()
            }
          } finally {
            pendingTurnStarts--
            resumeReady()
          }
        })
      }
      return next(e)
    })
    // Answered, interrupted, refused or ended by an API error: idle all the same.
    on('turn.complete', async ($, e, next) => {
      if (e.agentId === undefined) {
        const startGen = generation
        const startSession = sessionId
        const seq = ++idSeq
        await enqueueTurnEvent(async () => {
          let id: string | undefined
          try { id = await $.session.id() } catch {}
          if (id === undefined ? generation !== startGen : !validEvent(seq, startGen, startSession, id)) return
          const turnId = typeof e.turnId === 'string' ? e.turnId : undefined
          if (turnId !== undefined) {
            const ownerGen = turnOwners.get(turnId)
            if (ownerGen !== undefined && ownerGen !== generation) {
              turnOwners.delete(turnId)
              return
            }
            if (activeTurnId !== undefined && turnId !== activeTurnId) return
            turnOwners.delete(turnId)
          }
          activeTurnId = undefined
          turnActive = false
          if (inFlight && inFlight.gen === generation) {
            if (inFlight.phase === 'ready') {
              resumeReady()
            } else if (inFlight.phase === 'submitting' && (stalled || inFlight.turnSeen)) {
              clearTimer(inFlight)
              inFlight = null
              wake()
            }
          } else {
            wake()
          }
        })
      }
      return next(e)
    })
    hasTurnEvents = true
  } catch {
    // A Claude Code without turn events: messages go in at once, as before.
  }
  try {
    on('classic.PreModelSwitch', async ($, e, next) => {
      const op = switchingOp
      if (op === null || inFlight !== op || generation !== op.gen) return next(e)
      const requested = typeof (e as { requested_model?: unknown }).requested_model === 'string'
        ? (e as { requested_model: string }).requested_model
        : undefined
      if (requested !== undefined && op.switchingModel !== undefined && requested !== op.switchingModel) {
        return next(e)
      }
      let currentId: string
      try { currentId = await $.session.id() } catch { return next(e) }
      if (switchingOp !== op || inFlight !== op || generation !== op.gen || currentId !== op.sessionId) {
        return next(e)
      }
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
    let lastCheckedId = ''
    const stillOwns = async (op: Op) => {
      try {
        const currentId = await $.session.id()
        return inFlight === op && generation === op.gen && currentId === op.sessionId
      } catch {
        return false
      }
    }
    const release = (op: Op) => {
      if (inFlight !== op || generation !== op.gen) return
      clearTimer(op)
      op.resume = undefined
      if (switchingOp === op) switchingOp = null
      inFlight = null
    }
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
    const putBack = async (file: string | undefined, before: Record<string, any> | undefined, model: boolean, effort: boolean, op: Op) => {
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
      if (!changed || !(await stillOwns(op))) return
      await $.fs.write(file, JSON.stringify(after, null, 2) + '\n')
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
    const commands = async (prompt: Prompt, op: Op): Promise<{ aborted?: true, text?: string, context?: readonly string[] } | undefined> => {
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
      let ranModel = false
      let ranEffort = false
      try {
        if (model) {
          if (!(await stillOwns(op))) return { aborted: true }
          ranModel = true
          op.switchingModel = model
          switchingOp = op
          try { await run({ command: 'model', args: model }) } finally {
            op.switchingModel = undefined
            if (switchingOp === op) switchingOp = null
          }
        }
        if (effort) {
          if (!(await stillOwns(op))) return { aborted: true }
          ranEffort = true
          await run({ command: 'effort', args: effort })
        }
        if (!name) return undefined
        if (!(await stillOwns(op))) return { aborted: true }
        if (name === 'model') {
          ranModel = true
          op.switchingModel = args
          switchingOp = op
        }
        if (name === 'effort') ranEffort = true
        try { return await run({ command: name, args }) } finally {
          op.switchingModel = undefined
          if (switchingOp === op) switchingOp = null
        }
      } finally {
        if ((ranModel || ranEffort) && (await stillOwns(op))) {
          try { await putBack(file, before, ranModel, ranEffort, op) } catch {}
        }
      }
    }
    const submitNow = async (op: Op, text: string, asUser: boolean, became: (what: Record<string, unknown>) => Promise<void>) => {
      if (!(await stillOwns(op))) {
        release(op)
        return
      }
      if (isBusy()) {
        op.phase = 'ready'
        op.resume = () => { void submitNow(op, text, asUser, became) }
        return
      }
      op.resume = undefined
      op.phase = 'submitting'
      op.timer = $.clock.after(SUBMIT_MS, () => {
        if (inFlight !== op || generation !== op.gen || op.phase !== 'submitting') return
        stalled = true
      })
      try {
        const result = asUser
          ? await $.prompt.submit({ text, asUser: true })
          : await $.prompt.submit({ text })
        clearTimer(op)
        const current = inFlight === op && generation === op.gen
        const dropped = (result as { drop?: unknown }).drop
        if (current) {
          wake()
          if (dropped !== undefined || !hasTurnEvents || turnActive || op.turnSeen) {
            inFlight = null
          } else {
            op.phase = 'awaitingTurn'
          }
        }
        await became(dropped === undefined ? { startedAt: await $.clock.now() } : { refused: String(dropped) })
      } catch (error) {
        clearTimer(op)
        if (inFlight === op && generation === op.gen) {
          inFlight = null
          wake()
        }
        await became({ refused: String(error) })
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
          const current = await readSessionForPoll(() => $.session.id())
          if (current === null) return
          const { id, gen: pollGen } = current
          const due = ticks++ % CHECK_IN_EVERY === 0 || id !== lastCheckedId || needCheckIn
          if (!stalled && due) {
            needCheckIn = false
            const runs = await inTerminal()
            if (id !== lastCheckedId && runs) await listCommands(id)
            if (!stalled && generation === pollGen && id === sessionId) {
              lastCheckedId = id
              await $.fs.write(`${CHANNEL}/sessions/${id}.json`, JSON.stringify({ at: await $.clock.now(), version, channelVersion: runs ? CHANNEL_VERSION : WORDS_ONLY }))
            }
          }
          if (generation !== pollGen) return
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
            if (generation !== pollGen) return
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
            if (generation !== pollGen || isBusy() || inFlight !== null || stalled) continue
            const opGen = pollGen
            const opSession = id
            const takenAt = now
            // Claim before submit, so reloads never submit a prompt twice.
            await $.fs.write(path, JSON.stringify({ takenAt }))
            const became = async (what: Record<string, unknown>) => {
              try { await $.fs.write(path, JSON.stringify({ takenAt, ...what })) } catch {}
            }
            // A cancellation crossing the claim is acknowledged if submit has not
            // begun; after submit the service truthfully refuses to promise withdrawal.
            if (await $.fs.exists(cancel)) { await became({ cancelledAt: await $.clock.now() }); continue }
            if (generation !== opGen) return
            // Claim ownership before commands run so an unrelated turn.complete
            // cannot let a second message interleave before submit.
            const op: Op = { gen: opGen, sessionId: opSession, phase: 'preparing', turnSeen: false }
            inFlight = op
            const text = String(prompt.text)
            // Never await a prompt: check-ins must stay alive.
            void (async () => {
              let ran: { aborted?: true, text?: string, context?: readonly string[] } | undefined
              try {
                ran = await commands(prompt, op)
              } catch (error) {
                release(op)
                return became({ refused: String(error instanceof Error ? error.message : error) })
              }
              if (ran?.aborted) {
                release(op)
                return
              }
              // A command alone: no words follow, and the session is idle again
              // unless the command began a turn of its own.
              if (prompt.command !== undefined) {
                if (!(await stillOwns(op))) { release(op); return }
                release(op)
                const output = [ran?.text, ...(ran?.context ?? [])].filter(Boolean).join('\n\n')
                return became({ startedAt: await $.clock.now(), ...(output ? { output: output.slice(0, 20000) } : {}) })
              }
              if (text.trim() === '') {
                if (!(await stillOwns(op))) { release(op); return }
                release(op)
                return became({ startedAt: await $.clock.now() })
              }
              await submitNow(op, text, prompt.asUser === true, became)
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
    resetSession()
    try { await $.fs.write(`${CHANNEL}/sessions/${e.sessionId}.json`, JSON.stringify({ ended: await $.clock.now() })) } catch {}
    return next(e)
  })
}
