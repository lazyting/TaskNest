import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'

import './styles/variables.css'
import './styles/light.css'
import './styles/dark.css'
import './styles/mint.css'
import './styles/warm.css'

const app = createApp(App)
app.use(createPinia())
app.mount('#app')
