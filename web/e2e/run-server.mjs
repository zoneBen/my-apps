// Starts an isolated AppHub backend for Playwright E2E tests.
// Creates a temporary data directory and a fresh administrator account.
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const repoRoot = path.resolve(here, '../..')
const port = process.env.APP_HUB_E2E_PORT ?? '18090'

const binaries =
  process.platform === 'win32'
    ? ['target/debug/apphub.exe', 'target/release/apphub.exe']
    : ['target/debug/apphub', 'target/release/apphub']
const binary = binaries.map((rel) => path.join(repoRoot, rel)).find((candidate) => existsSync(candidate))
if (!binary) {
  console.error('apphub binary not found. Build it first: cargo build -p apphub')
  process.exit(1)
}

const dataRoot = mkdtempSync(path.join(tmpdir(), 'apphub-e2e-'))
const dataDir = path.join(dataRoot, 'data')

const create = spawnSync(
  binary,
  ['admin', 'create', '--username', 'admin', '--data-dir', dataDir],
  { env: { ...process.env, APPHUB_ADMIN_PASSWORD: 'Admin12345678' }, encoding: 'utf8' },
)
if (create.status !== 0) {
  console.error(create.stderr || create.stdout)
  process.exit(create.status ?? 1)
}

const server = spawn(binary, ['serve', '--data-dir', dataDir], {
  env: {
    ...process.env,
    APPHUB__SERVER__LISTEN: `127.0.0.1:${port}`,
    APPHUB__SERVER__COOKIE_SECURE: 'false',
    APPHUB__STORAGE__ROOT: path.join(dataRoot, 'storage'),
    APPHUB__LOG__DIR: path.join(dataRoot, 'logs'),
  },
  stdio: ['ignore', 'inherit', 'inherit'],
})

let stopping = false
function shutdown() {
  if (stopping) return
  stopping = true
  try {
    server.kill()
  } catch {
    // ignore
  }
  setTimeout(() => process.exit(0), 200)
}

process.on('SIGTERM', shutdown)
process.on('SIGINT', shutdown)
process.on('exit', () => {
  try {
    server.kill()
  } catch {
    // ignore
  }
})
server.on('exit', (code) => process.exit(code ?? 0))
