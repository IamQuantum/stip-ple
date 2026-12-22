import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { startInk } from '../lib/inks';
import Bar from './Bar.svelte';

await startInk();
export default mount(Bar, { target: document.getElementById('app')! });
