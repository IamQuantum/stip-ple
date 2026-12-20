import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type TabId = 'home' | 'phone' | 'notes' | 'claude';

export const toggleSheet = (): Promise<void> => invoke('toggle_sheet');
export const hideSheet = (): Promise<void> => invoke('hide_sheet');

export type Meters = { cpu: number; ram: number; battery: number | null; charging: boolean; net_bps: number };
export const readMeters = (): Promise<Meters> => invoke('read_meters');

export type WinDot = { id: number; title: string; app: string; focused: boolean };
/** The window's own icon as a PNG data URL; null when it has none. */
export const windowIcon = (id: number): Promise<string | null> => invoke('window_icon', { id });
export const listWindows = (): Promise<WinDot[]> => invoke('list_windows');
export const focusWindow = (id: number): Promise<void> => invoke('focus_window', { id });
export const onWindows = (cb: (w: WinDot[]) => void) => listen<WinDot[]>('windows', (e) => cb(e.payload));

export type Volume = { level: number; muted: boolean };
export const getVolume = (): Promise<Volume> => invoke('get_volume');
export const setVolume = (level: number): Promise<void> => invoke('set_volume', { level });
export const onVolume = (cb: (v: Volume) => void) => listen<Volume>('volume', (e) => cb(e.payload));

export const getBrightness = (): Promise<number | null> => invoke('get_brightness');
export const setBrightness = (level: number): Promise<void> => invoke('set_brightness', { level });
export const onBrightness = (cb: (level: number) => void) => listen<number>('brightness', (e) => cb(e.payload));

export type Toggle = 'wifi' | 'bluetooth' | 'do-not-disturb' | 'night-light';
export const getToggles = (): Promise<[Toggle, boolean][]> => invoke('get_toggles');
/** Resolves to the state Windows actually reached. */
export const setToggle = (toggle: Toggle, on: boolean): Promise<boolean> => invoke('set_toggle', { toggle, on });
/** Battery percentage, sent when the charger is plugged in. */
export const onCharging = (cb: (level: number) => void) => listen<number>('charging', (e) => cb(e.payload));

export type NetKind = 'wifi' | 'ethernet' | 'none';
export const getNetwork = (): Promise<NetKind> => invoke('get_network');
export const onNetwork = (cb: (n: NetKind) => void) => listen<NetKind>('network', (e) => cb(e.payload));

/** `charging`: the charger is plugged in. `battery`: null on a PC without one. */
export type Power = { battery: number | null; charging: boolean };
export const getPower = (): Promise<Power> => invoke('get_power');
export const onPower = (cb: (p: Power) => void) => listen<Power>('power', (e) => cb(e.payload));

/** One tray icon in the Background apps flyout; `icon` is a PNG data URL. */
export type TrayItem = { id: string; tip: string; icon: string | null };
export type TrayButton = 'left' | 'right' | 'double';
export const trayIcons = (): Promise<TrayItem[]> => invoke('tray_icons');
export const onTray = (cb: (items: TrayItem[]) => void) => listen<TrayItem[]>('tray', (e) => cb(e.payload));
export const trayClick = (id: string, button: TrayButton): Promise<void> => invoke('tray_click', { id, button });
export const toggleTray = (): Promise<void> => invoke('toggle_tray');
export const hideTray = (): Promise<void> => invoke('hide_tray');
export const onTrayOpen = (cb: (open: boolean) => void) => listen<boolean>('tray-open', (e) => cb(e.payload));
/** What the Sheet's window shows: the Sheet itself, or the Background apps flyout. */
export type PanelMode = 'sheet' | 'tray';
export const onPanelMode = (cb: (m: PanelMode) => void) => listen<PanelMode>('panel-mode', (e) => cb(e.payload));
