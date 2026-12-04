import './app.css'
import '@xterm/xterm/css/xterm.css'
import { mount } from 'svelte'
import App from './App.svelte'
mount(App, { target: document.getElementById('app') })
