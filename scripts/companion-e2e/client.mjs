// What a YTMDesktop client does, with the official socket.io-client: ask for a code, wait for the
// approval, connect, watch a like made in Limusic arrive, then undo it from here.
//
// Started by `cargo test -p limusic-app official_client -- --ignored`, which plays the user and
// Limusic. The one argument is the server's address.
import assert from "node:assert/strict";
import { io } from "socket.io-client";

const base = `http://${process.argv[2]}`;

async function call(path, body, token) {
	const res = await fetch(base + path, {
		method: body ? "POST" : "GET",
		headers: {
			...(body && { "content-type": "application/json" }),
			...(token && { authorization: token }),
		},
		body: body && JSON.stringify(body),
	});
	return { status: res.status, body: res.status === 204 ? null : await res.json() };
}

function connect(token) {
	return io(`${base}/api/v1/realtime`, {
		transports: ["websocket"],
		auth: { token },
		reconnection: false,
	});
}

/** The first state-update `wanted` accepts. */
function until(socket, wanted) {
	return new Promise((resolve, reject) => {
		const late = setTimeout(() => reject(new Error(`no update for ${wanted}`)), 5000);
		socket.on("state-update", function seen(state) {
			if (!wanted(state)) return;
			clearTimeout(late);
			socket.off("state-update", seen);
			resolve(state);
		});
	});
}

assert.deepEqual((await call("/metadata")).body, { apiVersions: ["v1"] });

const refused = connect("not a token");
const error = await new Promise((resolve) => refused.once("connect_error", resolve));
assert.match(error.message, /UNAUTHENTICATED/);
refused.close();

const appId = "limusic-e2e";
const asked = await call("/api/v1/auth/requestcode", {
	appId,
	appName: "Limusic e2e",
	appVersion: "1.0.0",
});
assert.match(asked.body.code, /^\d{4}$/);
const { body: granted } = await call("/api/v1/auth/request", { appId, code: asked.body.code });
const token = granted.token;
assert.ok(token);

const state = (await call("/api/v1/state", null, token)).body;
assert.equal(state.video.likeStatus, -1);

const socket = connect(token);
const first = until(socket, () => true);
await new Promise((resolve, reject) => {
	socket.once("connect", resolve);
	socket.once("connect_error", reject);
});
assert.equal((await first).video.id, state.video.id);

// The cue for the like on the other side.
const paused = until(socket, (s) => s.player.trackState === 0);
const liked = until(socket, (s) => s.video.likeStatus === 2);
assert.equal((await call("/api/v1/command", { command: "pause" }, token)).status, 204);
await paused;
await liked;

const undone = until(socket, (s) => s.video.likeStatus === 1);
assert.equal((await call("/api/v1/command", { command: "toggleLike" }, token)).status, 204);
await undone;

socket.close();
console.log("official socket.io-client: ok");
