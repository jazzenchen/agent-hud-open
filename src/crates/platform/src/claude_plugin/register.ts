import type { Register } from 'claude-code'

// Agent HUD's Claude Code plugin. ClaudeChannel::prepare_plugin substitutes a JSON-escaped absolute path.
// This is a hooks module: no Node imports, no new Claude process, no CLI -p.
const CHANNEL = __AGENT_HUD_CHANNEL_JSON__
const POLL_MS = 1000
const ACTIVE_MS = 200
const CHECK_IN_EVERY = 5
// What the channel's files carry: 3 adds a model, a thinking level and a
// slash command to a message, and the session's commands (`commands/<id>.json`).
// Only a session in a terminal (a background job's too) runs a command a
// plugin asks for: the Claude app queues it behind the person's next action,
// so a session there checks in as 2, words only.
const CHANNEL_VERSION = 3
const WORDS_ONLY = 2
// The first Claude Code that puts a plugin's prompt into the turn in progress
// (`wait: false`). An earlier one would hold it until that turn ends, so a
// session there does not say that it takes a steer (`steers`).
const STEERS_FROM = [2, 1, 333]
// The app's reason for a steer with no turn to go into (NO_TURN_TO_STEER).
const NO_TURN = 'No turn is in progress to steer'
// A command that has not run by then is given up, so the next message is not held.
const COMMAND_MS = 60_000
// A message's turn that has not begun by then is taken for stuck: Claude Code
// has the words and may never run them. The session then stops checking in until a turn
// begins, so it reads as out of reach and nothing more is left for it.
const SUBMIT_MS = 60_000
// The Claude app's own session tools, which only a session the app runs has.
// One there says so as it checks in (`archives`), and Agent HUD then asks the
// app through it to archive or restore a session the person chose there
// (`archives/<this session>/<id>.json`).
const APP = 'ccd_session_mgmt'
// How many check-ins look for them: the app connects them as a session starts.
const APP_LOOKS = 12
// Commands that open a picker when given nothing: in a background session
// nobody answers it, and every later message waits behind it.
const PICKERS = ['model', 'effort']

type Prompt = Record<string, unknown>

/** Whether Claude Code `version` is at least `least`, part by part. */
const from = (version: string, least: number[]) => {
  const parts = (version.split('-')[0] ?? '').split('.').map(Number)
  for (const [at, part] of least.entries()) {
    const here = parts[at] ?? 0
    if (here !== part) return here > part
  }
  return true
}

export const register: Register = on => {
  // Whether the main loop runs a turn now. A message waits in the channel
  // folder until it does not, and goes in one per turn: until then it can still
  // be withdrawn, and a person's own prompt typed meanwhile goes first
  // (agent-hud-open #145). A reload starts idle again.
  let running = false
  // The main loop's turn in progress, once Claude Code has begun it: what a
  // steer goes into. None where this Claude Code has no turn events.
  let turn: string | undefined
  // An interrupted transcript can end on a partial assistant message.
  // Publish the pinned prompt only after the main loop has also gone idle.
  let stoppedPrompt: string | undefined
  let hearsTurns = false
  // Steers Claude Code has and has not taken in yet, by their file, with what
  // says that they never went in.
  const entering = new Map<string, (reason: string) => Promise<void>>()
  // Whether a model switch now is one a message asked for: Claude Code then
  // asks no one whether to give up the cached conversation, as nobody is
  // there to answer in a background session.
  let switching = false
  // A message's words Claude Code has while their turn has not begun: the
  // clock that waits for it, whether it ran out (`stalled`), and whether the
  // session has just come back and is to check in at once (`woke`).
  let overdue: { cancel: () => void } | undefined
  let stalled = false
  let woke = false
  let signal: (() => void) | undefined
  // A turn began, or none will: nothing is waited for any more.
  const moved = () => {
    overdue?.cancel()
    overdue = undefined
    if (stalled) { stalled = false; woke = true }
  }
  try {
    on('turn.start', async ($, e, next) => {
      if (e.agentId === undefined) { running = true; stoppedPrompt = undefined; turn = e.turnId; moved(); woke = true; signal?.() }
      return next(e)
    })
    // Answered, interrupted, refused or ended by an API error: idle all the same.
    on('turn.complete', async ($, e, next) => {
      if (e.agentId === undefined && (!turn || !e.turnId || e.turnId === turn)) { running = false; turn = undefined; moved(); woke = true; signal?.() }
      return next(e)
    })
    hearsTurns = true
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
    const steers = hearsTurns && from(version, STEERS_FROM)
    const stops = hearsTurns && from(version, [2, 1, 353])
    let checking = false
    // Whether this process waits for the person's first message in the Claude
    // app, which starts one ahead for a session that is only looked at and
    // has it run nothing until then. Words submitted now would stay in its
    // queue, and be gone when the app closes it after a few idle minutes. A
    // session that had a turn here has a prompt of its own, so a reload of
    // the plugin does not read as asleep.
    let awake = false
    const asleep = async () => {
      if (awake || turn !== undefined) return !(awake = true)
      try {
        const waits = await $.env.get('CLAUDE_CODE_AWAIT_FIRST_MESSAGE')
        awake = !hearsTurns || waits !== '1' || (await $.session.info()).promptId !== undefined
      } catch { awake = true }
      return !awake
    }
    let slept = false
    let ticks = 0
    let last = ''
    let archives = false
    let looks = 0
    // Whether the app's session tools are here: asked of the one that only
    // tells of this session.
    const findApp = async () => {
      looks++
      try {
        archives = (await $.mcp.call(APP, 'get_session', { session_id: 'self' })).isError !== true
      } catch {}
    }
    // Asks the app to archive or restore each session left for that, and
    // writes back what it said: it has the last word, and is told nothing but
    // which session.
    const askApp = async (id: string) => {
      const folder = `${CHANNEL}/archives/${id}`
      if (!archives || !(await $.fs.exists(folder))) return
      for (const entry of await $.fs.list(folder)) {
        if (entry.kind !== 'file' || !entry.name.endsWith('.json')) continue
        const path = `${folder}/${entry.name}`
        const request = JSON.parse(await $.fs.read(path))
        const takenAt = await $.clock.now()
        if (request.takenAt !== undefined || typeof request.session !== 'string' || typeof request.archived !== 'boolean' || !(request.expiresAt > takenAt)) continue
        // Claimed first, so a reload never asks twice.
        await $.fs.write(path, JSON.stringify({ takenAt }))
        // Never awaited: the app may take a while, and check-ins go on.
        void (async () => {
          let came: Record<string, unknown>
          try {
            const { content, isError } = request.archived
              ? await $.mcp.call(APP, 'archive_session', { session_id: request.session, reason: 'Archived in Agent HUD' })
              : await $.mcp.call(APP, 'unarchive_session', { session_id: request.session })
            came = { isError, said: content.map(block => block.text ?? '').join('\n') }
          } catch (error) {
            came = { failed: String(error) }
          }
          try { await $.fs.write(path, JSON.stringify({ takenAt, ...came })) } catch {}
        })()
      }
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
    // Puts a steer's words into the turn in progress (`mode: 'steer'`). It
    // begins no turn and ends none, so what waits for this turn to end goes on
    // waiting. Claude Code takes the words in after the tool calls under way,
    // however long those run, and the submit settles only then: until it does
    // the file says that Claude Code has them (`queuedAt`) and for which turn
    // (`steering`). It then names the turn they went into (`steeredInto`), by
    // the prompt id the log and the hooks know it by; words that missed its
    // last step begin the next turn, and name none. A turn stopped first has
    // Claude Code drop them, which reads as refused. Returns once they are
    // handed over, so steers go in in the order they were left.
    const steer = async (path: string, prompt: Prompt, became: (what: Record<string, unknown>) => Promise<void>) => {
      const text = String(prompt.text)
      if (!steers) return became({ refused: 'This Claude Code takes no words into a turn in progress' })
      const queuedAt = await $.clock.now()
      const into = turn
      let id = into
      try { id = (await $.session.info()).promptId ?? into } catch {}
      // With no turn to go into they would begin one: refused, never queued instead.
      if (turn === undefined) return became({ refused: NO_TURN })
      if (turn !== into || (prompt.turn && prompt.turn !== into && prompt.turn !== id))
        return became({ refused: 'The Claude prompt has changed' })
      if (Number(prompt.expiresAt) <= await $.clock.now() || turn !== into)
        return became({ refused: 'The Claude steer is stale' })
      entering.set(path, refused => became({ refused }))
      const taken = (async () => prompt.asUser === true
        ? $.prompt.submit({ text, asUser: true, wait: false })
        : $.prompt.submit({ text, wait: false }))()
      const noted = became({ queuedAt, steering: id })
      void (async () => {
        let went: Record<string, unknown>
        try {
          const dropped = ((await taken) as { drop?: unknown }).drop
          const joined = turn === into
          went = dropped === undefined
            ? { startedAt: await $.clock.now(), ...(joined ? { steeredInto: id } : {}) }
            : { refused: String(dropped) }
        } catch (error) {
          went = { refused: String(error) }
        }
        await noted
        entering.delete(path)
        await became(went)
      })()
      return noted
    }
    // The slash commands the person can run here, for Agent HUD to offer.
    const listCommands = async (id: string) => {
      try {
        const list = (await $.command.list()).map(c => ({ name: c.name, description: c.description, source: c.source }))
        await $.fs.write(`${CHANNEL}/commands/${id}.json`, JSON.stringify({ at: await $.clock.now(), commands: list }))
      } catch {}
    }
    const poll = (urgent: boolean) => {
      if (checking) return
      checking = true
      void (async () => {
        try {
          // /clear and resume can change identity without another session.start.
          const id = await $.session.id()
          const sleeps = await asleep()
          if (slept && !sleeps) woke = true
          slept = sleeps
          if ((!urgent && ticks++ % CHECK_IN_EVERY === 0) || id !== last || woke) {
            const runs = await inTerminal()
            if (id !== last && runs) await listCommands(id)
            last = id
            woke = false
            if (!runs && !archives && looks < APP_LOOKS) await findApp()
            // No check-in while a message's turn is stuck: the last one runs
            // out, and Agent HUD keeps what comes next for the person.
            if (!stalled) await $.fs.write(`${CHANNEL}/sessions/${id}.json`, JSON.stringify({ at: await $.clock.now(), version, channelVersion: runs ? CHANNEL_VERSION : WORDS_ONLY, steers, archives, ...(stops ? { stopTurn: turn ?? null } : {}), ...(!running && stoppedPrompt ? { stoppedPrompt } : {}), ...(sleeps ? { asleep: true } : {}) }))
          }
          if (!urgent) await askApp(id)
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
          pending.sort((a, b) =>
            Number(a.prompt.at) - Number(b.prompt.at) ||
            Number(a.prompt.subMsNanos ?? 0) - Number(b.prompt.subMsNanos ?? 0) ||
            String(a.prompt.id).localeCompare(String(b.prompt.id)))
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
            // Held: nothing has taken it, so it can still be withdrawn. A
            // steer waits only for a turn about to begin.
            if (sleeps) continue
            const steering = prompt.mode === 'steer'
            const stopping = prompt.mode === 'stop'
            if (running && !stopping && !(steering && turn !== undefined)) continue
            const takenAt = now
            // Claim before submit, so reloads never submit a prompt twice.
            await $.fs.write(path, JSON.stringify({ takenAt }))
            const became = async (what: Record<string, unknown>) => {
              try { await $.fs.write(path, JSON.stringify({ takenAt, ...what })) } catch {}
            }
            // A cancellation crossing the claim is acknowledged if submit has not
            // begun; after submit the service truthfully refuses to promise withdrawal.
            if (await $.fs.exists(cancel)) { await became({ cancelledAt: await $.clock.now() }); continue }
            if (stopping) {
              // Only the native turn id is accepted by abort. The transcript
              // and the UI can instead name its prompt, which differs.
              const target = turn
              if (!stops || !target || !prompt.turn) {
                await became({ refused: 'The Claude turn has ended' })
                continue
              }
              try {
                const expected = prompt.turn
                if (expected && expected !== target && expected !== (await $.session.info()).promptId) {
                  await became({ refused: 'The Claude prompt has changed' })
                  continue
                }
                if (turn !== target || Number(prompt.expiresAt) <= await $.clock.now()) {
                  await became({ refused: 'The Claude stop is stale' })
                  continue
                }
                await $.turn.abort({ turnId: target })
                if (!turn || turn === target) { stoppedPrompt = expected; woke = true }
                await became({ stoppedAt: await $.clock.now(), stopped: target })
              } catch (error) {
                await became({ refused: String(error) })
              }
              continue
            }
            if (steering) {
              await steer(path, prompt, became)
              continue
            }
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
              // The words stay taken (`takenAt`) however long their turn takes
              // to begin: Claude Code has them and may still run them, so they
              // are never offered again. What comes after stays in the folder,
              // where it can be withdrawn.
              overdue?.cancel()
              overdue = $.clock.after(SUBMIT_MS, () => { overdue = undefined; stalled = true })
              try {
                const result = prompt.asUser === true
                  ? await $.prompt.submit({ text, asUser: true })
                  : await $.prompt.submit({ text })
                const dropped = (result as { drop?: unknown }).drop
                // Dropped, no turn began: the next message need not wait.
                if (dropped !== undefined) running = false
                // Where Claude Code tells of its turns, only a turn that began
                // ends the wait; elsewhere its taking the words has to do.
                if (dropped !== undefined || !hearsTurns) moved()
                await became(dropped === undefined ? { startedAt: await $.clock.now() } : { refused: String(dropped) })
              } catch (error) {
                running = false
                moved()
                await became({ refused: String(error) })
              }
            })()
          }
        } catch {
          // One failed pass retries on the next clock; expired check-in hides reachability.
        } finally { checking = false }
      })()
    }
    // Only active turns need a low-latency inbox. The regular clock
    // still owns idle work, archive requests and periodic check-ins.
    signal = () => poll(true)
    $.clock.every(ACTIVE_MS, () => { if (turn || woke) poll(true) })
    $.clock.every(POLL_MS, () => poll(false))
    return started
  })
  on('session.end', async ($, e, next) => {
    signal = undefined
    // The process ends: what Claude Code had not taken in by now it never
    // does, not even when the session is resumed.
    if (!['clear', 'resume', 'unload'].includes(e.reason)) {
      await Promise.all([...entering.values()].map(refuse => refuse('The session ended before it read this')))
    }
    try { await $.fs.write(`${CHANNEL}/sessions/${e.sessionId}.json`, JSON.stringify({ ended: await $.clock.now() })) } catch {}
    return next(e)
  })
}
