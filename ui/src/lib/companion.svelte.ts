// The companion server's state (src-tauri/src/companion): the Integrations tab and the approval
// prompt draw it, and Rust sends it again as `companion-status` whenever it moves.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface CompanionApp {
	id: string;
	appId: string;
	appName: string;
	appVersion: string;
}

export interface CompanionStatus {
	enabled: boolean;
	running: boolean;
	port: number;
	/** `port_in_use`, or the system's own words. */
	error: string | null;
	/** Seconds before "allow new apps" goes off by itself; null when it is off. */
	allowNewSecs: number | null;
	apps: CompanionApp[];
	/** Apps waiting for an answer, oldest first. */
	requests: (CompanionApp & { code: string })[];
}

export const companion = $state<{ status: CompanionStatus | null }>({ status: null });

function apply(status: CompanionStatus) {
	companion.status = status;
}

export async function loadCompanion() {
	apply(await invoke<CompanionStatus>('companion_status'));
}

/** Turning it on while it is on tries again, after a taken port. */
export async function setCompanionEnabled(enabled: boolean) {
	apply(await invoke<CompanionStatus>('companion_set_enabled', { enabled }));
}

export async function allowNewApps(allow: boolean) {
	apply(await invoke<CompanionStatus>('companion_allow_new', { allow }));
}

/** False when the app had given up waiting already. */
export function answerCompanion(id: string, allow: boolean) {
	return invoke<boolean>('companion_answer', { id, allow });
}

export async function revokeCompanion(id: string) {
	apply(await invoke<CompanionStatus>('companion_revoke', { id }));
}

export function onCompanionStatus(): Promise<UnlistenFn> {
	return listen<CompanionStatus>('companion-status', (e) => apply(e.payload));
}
