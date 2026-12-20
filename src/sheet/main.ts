import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { applyInk, DEFAULT_INK } from '../lib/inks';
import Sheet from './Sheet.svelte';

applyInk(DEFAULT_INK, document.documentElement);
export default mount(Sheet, { target: document.getElementById('app')! });
