import './app.css'
import '@xterm/xterm/css/xterm.css'
import { mount } from 'svelte'
import App from './App.svelte'
import PhoneOnly from './components/PhoneOnly.svelte'
import { setTheme } from './lib/theme.js'

// the cached theme goes on before the first paint, so a rose phone doesn't flash paper
try { setTheme(JSON.parse(localStorage.getItem('hx.ui') || '{}').theme) } catch { setTheme('paper') }

// hxgo is a phone app. A touch screen whose short side is phone-sized gets the editor;
// tablets and desktops get a notice, and never open sockets (so they can't take the
// session from the phone). ?anysize skips the check, for development.
const short = Math.min(screen.width, screen.height)
const touch = matchMedia('(pointer: coarse)').matches || navigator.maxTouchPoints > 0
const phone = touch && short <= 540
const dev = new URLSearchParams(location.search).has('anysize')
mount(phone || dev ? App : PhoneOnly, { target: document.getElementById('app') })
