const STRINGS = {
  en: {
    openOther: 'Open another', minimize: 'Minimize', maximize: 'Maximize', close: 'Close',
    drop: 'Drop a video here', dropHint: 'or click to choose one',
    shortcuts: 'Space play · I start · O end · arrows step',
    result: 'Result', play: 'Play', mute: 'Mute', start: 'Start', end: 'End',
    full: 'Full frame', crop: 'Crop', zoom: 'Zoom', free: 'Free',
    exact: 'Exact cut', exactHint: 'Cut on the exact frame (re-encodes)',
    turbo: 'GPU turbo', turboHint: 'Much faster export using your graphics card; slightly larger files',
    export: 'Export', lossless: 'Lossless', highQuality: 'High quality',
    preparing: 'Preparing preview for this format…', exporting: 'Exporting…', cancel: 'Cancel',
    saved: 'Saved: {0}', show: 'Show in folder', ok: 'OK', left: '{0} left',
    video: 'Video', allFiles: 'All files', suffix: 'cut',
    unreadable: "That file doesn't look like a readable video.",
    same_file: 'Choose another name: the original video is never overwritten.',
    engine: 'Could not set up the video engine', save: 'Could not save', ffmpeg: 'FFmpeg failed',
  },
  es: {
    openOther: 'Abrir otro', minimize: 'Minimizar', maximize: 'Maximizar', close: 'Cerrar',
    drop: 'Arrastra un video aquí', dropHint: 'o haz clic para elegirlo',
    shortcuts: 'Espacio reproduce · I inicio · O fin · flechas avanzan',
    result: 'Resultado', play: 'Reproducir', mute: 'Silenciar', start: 'Inicio', end: 'Fin',
    full: 'Completo', crop: 'Recortar', zoom: 'Zoom', free: 'Libre',
    exact: 'Corte exacto', exactHint: 'Corta en el fotograma exacto (recodifica)',
    turbo: 'Turbo GPU', turboHint: 'Exporta mucho más rápido con tu tarjeta gráfica; archivos algo mayores',
    export: 'Exportar', lossless: 'Sin pérdida', highQuality: 'Alta calidad',
    preparing: 'Preparando vista previa de este formato…', exporting: 'Exportando…', cancel: 'Cancelar',
    saved: 'Guardado: {0}', show: 'Mostrar en carpeta', ok: 'Cerrar', left: 'quedan {0}',
    video: 'Video', allFiles: 'Todos los archivos', suffix: 'recorte',
    unreadable: 'Ese archivo no parece un video que se pueda leer.',
    same_file: 'Elige otro nombre: el video original no se sobrescribe.',
    engine: 'No se pudo preparar el motor de video', save: 'No se pudo guardar', ffmpeg: 'FFmpeg falló',
  },
};

let lang = 'en';
try {
  lang = localStorage.getItem('lang') || (navigator.language.startsWith('es') ? 'es' : 'en');
} catch { /* storage unavailable: keep English */ }

const t = (key, ...args) => (STRINGS[lang][key] ?? key).replace('{0}', args[0]);

// Rust errors arrive as "code" or "code: detail".
function errorText(error) {
  const [code, ...detail] = String(error).split(': ');
  if (!STRINGS[lang][code]) return String(error);
  return detail.length ? `${t(code)}: ${detail.join(': ')}` : t(code);
}

function applyLanguage() {
  document.documentElement.lang = lang;
  for (const el of document.querySelectorAll('[data-i18n]')) el.textContent = t(el.dataset.i18n);
  for (const el of document.querySelectorAll('[data-i18n-title]')) el.title = t(el.dataset.i18nTitle);
  for (const el of document.querySelectorAll('[data-i18n-label]')) {
    el.setAttribute('aria-label', t(el.dataset.i18nLabel));
    el.title = t(el.dataset.i18nLabel);
  }
  document.getElementById('lang').textContent = lang === 'en' ? 'ES' : 'EN';
}
