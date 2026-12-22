import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { startInk } from '../lib/inks';
import Panel from './Panel.svelte';

await startInk();
export default mount(Panel, { target: document.getElementById('app')! });
