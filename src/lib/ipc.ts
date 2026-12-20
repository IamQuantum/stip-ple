import { invoke } from '@tauri-apps/api/core';

export type TabId = 'home' | 'phone' | 'notes' | 'claude';

export const toggleSheet = (): Promise<void> => invoke('toggle_sheet');
export const hideSheet = (): Promise<void> => invoke('hide_sheet');
