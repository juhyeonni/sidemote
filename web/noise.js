// The phone's half of Noise_NNpsk0_25519_ChaChaPoly_SHA256 (https://noiseprotocol.org/noise.html).
// The page comes over plain HTTP, where browsers withhold WebCrypto, hence the libraries.
import { chacha20poly1305 } from '@noble/ciphers/chacha.js'
import { x25519 } from '@noble/curves/ed25519.js'
import { hmac } from '@noble/hashes/hmac.js'
import { sha256 } from '@noble/hashes/sha2.js'
import { concatBytes, utf8ToBytes } from '@noble/hashes/utils.js'

const NAME = 'Noise_NNpsk0_25519_ChaChaPoly_SHA256'
const NOTHING = new Uint8Array(0)
// Every message is filled up to a multiple of this, so that its size does not tell what was typed.
const BLOCK = 64

function derive(chainingKey, input, count) {
  const secret = hmac(sha256, chainingKey, input)
  const keys = []
  for (let i = 1; i <= count; i++) {
    keys.push(hmac(sha256, secret, concatBytes(keys.at(-1) ?? NOTHING, Uint8Array.of(i))))
  }
  return keys
}

class Cipher {
  constructor(key) {
    this.key = key
    this.count = 0n
  }

  next(associated) {
    const nonce = new Uint8Array(12)
    new DataView(nonce.buffer).setBigUint64(4, this.count++, true)
    return chacha20poly1305(this.key, nonce, associated)
  }

  encrypt(plain, associated = NOTHING) {
    return this.next(associated).encrypt(plain)
  }

  decrypt(sealed, associated = NOTHING) {
    return this.next(associated).decrypt(sealed)
  }
}

export class Session {
  constructor(secret) {
    this.ready = false
    this.hash = sha256(utf8ToBytes(NAME))
    this.chainingKey = this.hash
    this.mixHash(NOTHING)
    const [chainingKey, hash, key] = derive(this.chainingKey, utf8ToBytes(secret), 3)
    this.chainingKey = chainingKey
    this.mixHash(hash)
    this.cipher = new Cipher(key)
  }

  mixHash(data) {
    this.hash = sha256(concatBytes(this.hash, data))
  }

  mixKey(input) {
    const [chainingKey, key] = derive(this.chainingKey, input, 2)
    this.chainingKey = chainingKey
    this.cipher = new Cipher(key)
  }

  hello() {
    this.ephemeral = x25519.keygen()
    this.mixHash(this.ephemeral.publicKey)
    this.mixKey(this.ephemeral.publicKey)
    const proof = this.cipher.encrypt(NOTHING, this.hash)
    this.mixHash(proof)
    return concatBytes(this.ephemeral.publicKey, proof)
  }

  // Throws unless the Mac knows the secret too.
  finish(answer) {
    const theirs = answer.slice(0, 32), proof = answer.slice(32)
    this.mixHash(theirs)
    this.mixKey(theirs)
    this.mixKey(x25519.getSharedSecret(this.ephemeral.secretKey, theirs))
    this.cipher.decrypt(proof, this.hash)
    const [sending, receiving] = derive(this.chainingKey, NOTHING, 2)
    this.sending = new Cipher(sending)
    this.receiving = new Cipher(receiving)
    this.ephemeral = this.chainingKey = this.cipher = null
    this.ready = true
  }

  seal(text) {
    const plain = utf8ToBytes(text)
    const padded = new Uint8Array(Math.ceil(plain.length / BLOCK) * BLOCK).fill(0x20)
    padded.set(plain)
    return this.sending.encrypt(padded)
  }

  open(sealed) {
    return new TextDecoder().decode(this.receiving.decrypt(sealed)).trimEnd()
  }
}
