import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { startInk } from '../lib/inks';
import { startMood } from '../lib/mood.svelte';
import { startSettings } from '../lib/settings.svelte';
import Panel from './Panel.svelte';

await Promise.all([startInk(), startSettings()]);
startMood();
export default mount(Panel, { target: document.getElementById('app')! });
