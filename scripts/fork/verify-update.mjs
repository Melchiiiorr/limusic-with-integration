// Checks an installer the way installed copies will: its .sig against the public key in
// tauri.conf.json. Releasing one signed with another key would leave every install unable to update.
//
//     node scripts/fork/verify-update.mjs --key-only
//     node scripts/fork/verify-update.mjs <installer>
import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync } from 'node:fs';

const fail = (why) => {
	console.error(`::error::${why}`);
	process.exit(1);
};

/** The base64 line of a minisign file, which Tauri wraps in base64 once more. */
const payload = (wrapped) =>
	Buffer.from(Buffer.from(wrapped.trim(), 'base64').toString('utf8').split('\n')[1] ?? '', 'base64');

const { pubkey } = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).plugins.updater;
const key = payload(pubkey);
if (key.length !== 42) fail('tauri.conf.json has no valid updater public key yet: see FORK.md, "Signing key"');
if (process.argv[2] === '--key-only') process.exit(0);

const installer = process.argv[2];
const sig = payload(readFileSync(`${installer}.sig`, 'utf8'));
if (sig.length !== 74 || sig.subarray(0, 2).toString() !== 'ED') fail('unexpected signature format');
if (!sig.subarray(2, 10).equals(key.subarray(2, 10)))
	fail('the installer is signed with another key than the public key in tauri.conf.json');
const publicKey = createPublicKey({
	key: { kty: 'OKP', crv: 'Ed25519', x: key.subarray(10).toString('base64url') },
	format: 'jwk'
});
const digest = createHash('blake2b512').update(readFileSync(installer)).digest();
if (!verify(null, digest, publicKey, sig.subarray(10))) fail('the signature does not match the installer');
console.log('signature ok');
