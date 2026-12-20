import { invoke } from '@tauri-apps/api/core';

export type TabId = 'home' | 'phone' | 'notes' | 'claude';

export const toggleSheet = (): Promise<void> => invoke('toggle_sheet');
export const hideSheet = (): Promise<void> => invoke('hide_sheet');

export type Meters = { cpu: number; ram: number; battery: number | null; charging: boolean; net_bps: number };
export const readMeters = (): Promise<Meters> => invoke('read_meters');
