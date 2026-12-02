import { mount } from 'svelte'
import './app.css'
import { initAppearance } from './lib/craft/theme.svelte'
import App from './App.svelte'

initAppearance()

const target = document.getElementById('app')
if (!target) {
  throw new Error('DashCraft: #app mount point is missing from index.html')
}

const app = mount(App, { target })

export default app
