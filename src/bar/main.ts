import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { startInk } from '../lib/inks';
import { startMood } from '../lib/mood.svelte';
import { startSettings } from '../lib/settings.svelte';
import Bar from './Bar.svelte';

await Promise.all([startInk(), startSettings()]);
startMood();
export default mount(Bar, { target: document.getElementById('app')! });
