// The version of a build of this fork: upstream's, then the fork's own number.
//
//     node scripts/fork/set-version.mjs 7
//
//   upstream 1.6.0-rc.5  ->  1.6.0-rc.5.fork.7
//   upstream 1.6.0       ->  1.6.0-release.fork.7
//
// "release", not a bare 1.6.0-fork.7: a suffix compares by letters, and `fork` sorts before `rc`,
// so installs on 1.6.0-rc.5.fork.6 would never be offered it.
//
// Run by fork-release.yml on its own copy and never committed, so the version lines keep merging
// from upstream without a conflict. Prints the version.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export function forkVersion(upstream, n) {
	if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(upstream)) throw new Error(`unexpected version ${upstream}`);
	if (upstream.includes('fork')) throw new Error(`${upstream} is already a fork version`);
	if (!/^[1-9]\d*$/.test(String(n))) throw new Error(`the fork number must be 1 or more, not ${n}`);
	return upstream.includes('-') ? `${upstream}.fork.${n}` : `${upstream}-release.fork.${n}`;
}

function replaceOnce(file, from, to) {
	const text = readFileSync(file, 'utf8');
	if (text.split(from).length !== 2) throw new Error(`${file}: expected ${from} exactly once`);
	writeFileSync(file, text.replace(from, to));
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
	const upstream = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version;
	const version = forkVersion(upstream, process.argv[2]);
	replaceOnce('src-tauri/tauri.conf.json', `"version": "${upstream}"`, `"version": "${version}"`);
	replaceOnce('Cargo.toml', `version = "${upstream}"\nedition`.replace('\n', readFileSync('Cargo.toml', 'utf8').includes('\r\n') ? '\r\n' : '\n'), `version = "${version}"\nedition`);
	console.log(version);
}
