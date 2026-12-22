import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { startInk } from '../lib/inks';
import { toggleSheet } from '../lib/ipc';
import { startMood } from '../lib/mood.svelte';
import { prefs, startSettings } from '../lib/settings.svelte';
import Panel from './Panel.svelte';

await startSettings();
await startInk();
startMood();
export default mount(Panel, { target: document.getElementById('app')! });
// a new install greets the person once
if (prefs.setup) toggleSheet();
