import '@fontsource-variable/geist';
import './lib/styles/tokens.css';
import './lib/styles/base.css';
import './lib/styles/motion.css';
import { mount } from 'svelte';
import App from './App.svelte';
import TrayMenu from './TrayMenu.svelte';
import { initApi } from './lib/api';
import { startCalm } from './lib/util/calm';
import { isLinux } from './lib/util/platform';

// Linux : WebKitGTK refait chaque flou d'arrière-plan à chaque image, base.css les retire (classe `linux`).
if (isLinux) {
  document.documentElement.classList.add('linux');
  startCalm();
}

await initApi();

// La même page sert la fenêtre principale et le menu de l'icône (index.html#tray).
const root = location.hash === '#tray' ? TrayMenu : App;
mount(root, { target: document.getElementById('app')! });
