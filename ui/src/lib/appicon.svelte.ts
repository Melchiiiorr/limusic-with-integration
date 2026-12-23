// The app icon the user picked (#173). Rust owns the OS-facing surfaces (window, taskbar, tray);
// this is only the copy the SPA draws in the titlebar, so the two never disagree.

import { convertFileSrc } from '@tauri-apps/api/core';
import { appIconPath, setAppIcon } from './api';
import { mode } from 'mode-watcher';
import onLight from '$lib/assets/favicon.svg';
import onDark from '$lib/assets/favicon-dark.svg';

let picked = $state<string | null>(null);

/** The picked icon, or this fork's own: the black one on a light theme, the white one on a dark. */
export const appIcon = {
	get src(): string {
		return picked ?? (mode.current === 'dark' ? onDark : onLight);
	}
};

/**
 * Re-read the icon from Rust. The cache-buster matters: replacing the icon keeps the same path,
 * and the webview would otherwise redraw the image it already has.
 */
export async function loadAppIcon(): Promise<void> {
	const path = await appIconPath();
	picked = path ? `${convertFileSrc(path)}?v=${Date.now()}` : null;
}

export async function chooseAppIcon(path: string | null): Promise<void> {
	await setAppIcon(path);
	await loadAppIcon();
}
