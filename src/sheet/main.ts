import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { applyInk, DEFAULT_INK } from '../lib/inks';
import Panel from './Panel.svelte';

applyInk(DEFAULT_INK, document.documentElement);
export default mount(Panel, { target: document.getElementById('app')! });
