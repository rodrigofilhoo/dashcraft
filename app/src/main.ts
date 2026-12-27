import { mount } from 'svelte'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import './app.css'
import { initAppearance } from './lib/craft/theme.svelte'
import App from './App.svelte'
import PowerQueryWindow from './PowerQueryWindow.svelte'

initAppearance()

const target = document.getElementById('app')
if (!target) {
  throw new Error('DashCraft: #app mount point is missing from index.html')
}

const isPowerQueryWindow =
  new URLSearchParams(window.location.search).get('window') === 'power-query' ||
  (isTauri() && getCurrentWindow().label === 'power-query')
const app = mount(isPowerQueryWindow ? PowerQueryWindow : App, { target })

export default app
