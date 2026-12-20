import { mount } from 'svelte';
import '../styles/fonts.css';
import '../styles/base.css';
import { applyInk, DEFAULT_INK } from '../lib/inks';
import Bar from './Bar.svelte';

applyInk(DEFAULT_INK, document.documentElement);
export default mount(Bar, { target: document.getElementById('app')! });
