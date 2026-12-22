import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import QuickChat from './views/QuickChat.vue'
import './theme/tokens.css'
import './styles.css'

// The quick chat window loads the same page with #quick.
const root = location.hash === '#quick' ? QuickChat : App
createApp(root).use(createPinia()).mount('#app')
