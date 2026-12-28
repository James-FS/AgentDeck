// Offline signing step. Supply a PKCS#8 Ed25519 PEM through stdin only.
import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [build, output] = process.argv.slice(2)
if (process.argv.length !== 4) throw Error('Usage: node sign-update.mjs BUILD_DIRECTORY NEW_FEED_DIRECTORY')
const { version } = JSON.parse(readFileSync(join(build, 'backend/tauri.conf.json'), 'utf8'))
const expected = process.env.AGENTDECK_UPDATE_PUBLIC_KEY
if (!/^[a-f0-9]{64}$/i.test(expected)) throw Error('Expected the installed update public key in hex')
const bytes = readFileSync(join(build, 'AgentDeck-Setup.exe'))
if (!bytes.length || bytes.length > 256 * 1024 * 1024) throw Error('Invalid installer size')
const sha256 = createHash('sha256').update(bytes).digest('hex')
const pem = readFileSync(0)
const key = createPrivateKey(pem)
pem.fill(0)
if (key.asymmetricKeyType !== 'ed25519') throw Error('An Ed25519 key is required')
const pub = createPublicKey(key)
const raw = Buffer.from(pub.export({ format: 'jwk' }).x, 'base64url')
if (!raw.equals(Buffer.from(expected, 'hex'))) throw Error('Signing key does not match the installed trust root')
const message = Buffer.from('AgentDeck/update/v1\n' + version + '\n' + sha256)
const signature = sign(null, message, key)
if (!verify(null, message, pub, signature)) throw Error('Signature check failed')
mkdirSync(output)
writeFileSync(join(output, 'update.bin'), bytes, { flag: 'wx' })
writeFileSync(join(output, 'update.json'), JSON.stringify({ version, sha256, signature: [...signature] }), { flag: 'wx' })
