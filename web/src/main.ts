import { createApp } from 'vue'
import { VueQueryPlugin } from '@tanstack/vue-query'

import App from './App.vue'
import router from './router'
import { pinia } from './stores'

import './styles/tokens.css'
import './styles/base.css'
import './styles/public.css'
import './styles/hero.css'
import './styles/tutorial.css'
import './styles/admin.css'

const app = createApp(App)

app.use(pinia)
app.use(VueQueryPlugin)
app.use(router)

app.mount('#app')
