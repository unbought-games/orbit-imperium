import { readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { parseEnv } from 'node:util'

const keys = [
  'ORBIT_PRESS_OPENAI_API_KEY',
  'ORBIT_PRESS_EDITOR_MODEL',
  'ORBIT_PRESS_WRITER_MODEL',
  'ORBIT_PRESS_IMAGE_MODEL',
]

/** The local launcher reads only the newspaper settings. Explicit environment wins. */
export function pressServerEnv(
  env,
  file = join(homedir(), '.config', 'orbit-imperium', 'press.env'),
) {
  let values
  try {
    values = parseEnv(readFileSync(file, 'utf8'))
  } catch (error) {
    if (error.code === 'ENOENT') return env
    throw error
  }
  const local = { ...env }
  for (const key of keys) {
    if (local[key] === undefined && values[key] !== undefined)
      local[key] = values[key]
  }
  return local
}

export function pressBrowserDevEnv(env) {
  const browser = { ...env }
  delete browser.ORBIT_PRESS_OPENAI_API_KEY
  return browser
}
