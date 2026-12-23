// The fork's versions must always read as newer to the updater's page side (ui/src/lib/version.ts):
//
//     node --experimental-strip-types scripts/fork/version.check.mjs
import { isNewer } from '../../ui/src/lib/version.ts';
import { forkVersion } from './set-version.mjs';

const order = [
	'1.5.0',
	'1.6.0-rc.5',
	forkVersion('1.6.0-rc.5', 1),
	forkVersion('1.6.0-rc.5', 2),
	forkVersion('1.6.0-rc.5', 10),
	forkVersion('1.6.0-rc.6', 11),
	forkVersion('1.6.0-rc.10', 12),
	forkVersion('1.6.0', 13),
	forkVersion('1.6.0', 14),
	forkVersion('1.6.1-rc.1', 15),
	forkVersion('1.6.1', 16)
];
for (let i = 0; i < order.length; i++)
	for (let j = 0; j < order.length; j++)
		if (isNewer(order[i], order[j]) !== i > j) throw new Error(`${order[i]} against ${order[j]}`);
for (const bad of [['1.6.0', 0], ['1.6.0-rc.5.fork.1', 2], ['latest', 1]]) {
	let threw = false;
	try { forkVersion(...bad); } catch { threw = true; }
	if (!threw) throw new Error(`accepted ${bad}`);
}
console.log('ok');
