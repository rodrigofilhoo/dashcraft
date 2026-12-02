import { mount } from 'svelte'
import './app.css'
import { initAppearance } from './lib/craft/theme.svelte'
import DesignGallery from './lib/craft/gallery/DesignGallery.svelte'

initAppearance()

const target = document.getElementById('gallery')
if (!target) {
  throw new Error('DashCraft Gallery: #gallery mount point is missing from gallery.html')
}

const app = mount(DesignGallery, { target })

export default app
