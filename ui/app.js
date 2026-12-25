const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const video = $('video'), box = $('box'), overlay = $('overlay'), track = $('track');
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const MIN = 0.1;

let path = null, info = null, start = 0, end = 0;
let mode = 'none', ratio = 0, rect = null;
let busy = false, proxied = false, loadId = 0, gpu = null;
const pip = $('pip'), canvas = pip.querySelector('canvas');

// ---------- Window ----------
const appWindow = window.__TAURI__.window.getCurrentWindow();
$('min').onclick = () => appWindow.minimize();
$('max').onclick = () => appWindow.toggleMaximize();
$('close').onclick = () => appWindow.close();

// ---------- Open ----------
async function choose() {
  const p = await invoke('pick', { videoLabel: t('video'), allLabel: t('allFiles') });
  if (p) load(p);
}
$('drop').onclick = choose;
$('openOther').onclick = choose;

listen('tauri://drag-enter', () => document.body.classList.add('dragging'));
listen('tauri://drag-leave', () => document.body.classList.remove('dragging'));
listen('tauri://drag-drop', ({ payload }) => {
  document.body.classList.remove('dragging');
  if (payload.paths?.[0]) load(payload.paths[0]);
});

async function load(p) {
  if (busy) return;
  const id = ++loadId;
  try {
    const i = await invoke('open', { path: p });
    if (id !== loadId) return;
    path = p; info = i; proxied = false;
    start = 0; end = i.duration;
    $('name').textContent = p.split(/[\\/]/).pop();
    document.body.classList.remove('empty');
    hideToast();
    setMode('none');
    clearStrip();
    video.src = convertFileSrc(p);
    drawTimes();
    fitStage();
  } catch (e) {
    showError(e);
  }
}

// When WebView2 cannot show a format, make a light copy just for watching.
async function makePreview() {
  if (proxied || !path) return;
  proxied = true;
  const id = loadId;
  startTask(t('preparing'));
  try {
    const p = await invoke('preview', { path, length: info.duration });
    if (id === loadId && p) video.src = convertFileSrc(p) + '?v=' + id;
    hideToast();
  } catch (e) {
    showError(e);
  } finally {
    endTask();
  }
}
video.onerror = makePreview;
video.onloadedmetadata = () => {
  if (!video.videoWidth) return makePreview();
  video.currentTime = start;
  fitStage();
  buildStrip(loadId);
};
video.onseeked = drawResult;

// ---------- Viewer size ----------
function frameRatio() {
  return video.videoWidth ? video.videoWidth / video.videoHeight : info.width / info.height;
}
function fitStage() {
  if (!info) return;
  const area = $('stageArea').getBoundingClientRect();
  const r = frameRatio();
  const w = Math.min(area.width, area.height * r);
  $('stage').style.width = `${w}px`;
  $('stage').style.height = `${w / r}px`;
}
new ResizeObserver(fitStage).observe($('stageArea'));

// ---------- Thumbnails ----------
function clearStrip() {
  const strip = $('strip');
  strip.getContext('2d').clearRect(0, 0, strip.width, strip.height);
}
// A second, hidden player walks through the video without disturbing the main one.
async function buildStrip(id) {
  const strip = $('strip'), ctx = strip.getContext('2d');
  const probe = document.createElement('video');
  probe.muted = true;
  probe.preload = 'auto';
  const next = (event) => new Promise((done, fail) => {
    probe.addEventListener(event, done, { once: true });
    probe.addEventListener('error', fail, { once: true });
  });
  try {
    probe.src = video.src;
    await next('loadeddata');
    const { width, height } = track.getBoundingClientRect();
    strip.width = Math.round(width * devicePixelRatio);
    strip.height = Math.round(height * devicePixelRatio);
    const frame = probe.videoWidth / probe.videoHeight;
    const count = clamp(Math.ceil(strip.width / (strip.height * frame)), 6, 24);
    const cell = strip.width / count;
    for (let i = 0; i < count && id === loadId; i++) {
      const seeked = next('seeked');
      probe.currentTime = ((i + 0.5) / count) * probe.duration;
      await seeked;
      if (id !== loadId) break;
      // Centre-crop each frame to fill its cell.
      const sw = Math.min(probe.videoWidth, probe.videoHeight * (cell / strip.height));
      const sh = Math.min(probe.videoHeight, sw * (strip.height / cell));
      ctx.drawImage(probe, (probe.videoWidth - sw) / 2, (probe.videoHeight - sh) / 2, sw, sh,
        i * cell, 0, Math.ceil(cell), strip.height);
    }
  } catch { /* thumbnails are decoration: skip them */ }
  probe.removeAttribute('src');
  probe.load();
}

// ---------- Time ----------
function format(t) {
  const h = Math.floor(t / 3600), m = Math.floor(t / 60) % 60;
  const s = (t % 60).toFixed(2).padStart(5, '0');
  return h ? `${h}:${String(m).padStart(2, '0')}:${s}` : `${m}:${s}`;
}
function parse(text) {
  const parts = text.trim().replace(',', '.').split(':').map(Number);
  return parts.some((n) => !Number.isFinite(n) || n < 0) || !text.trim()
    ? null : parts.reduce((total, n) => total * 60 + n, 0);
}
const pct = (t) => `${(t / info.duration) * 100}%`;

function drawTimes() {
  $('hStart').style.left = pct(start);
  $('hEnd').style.left = pct(end);
  $('range').style.left = pct(start);
  $('range').style.width = pct(end - start);
  $('before').style.width = pct(start);
  $('after').style.left = pct(end);
  $('tStart').value = format(start);
  $('tEnd').value = format(end);
  describe();
}
function setTime(which, t) {
  if (which === 'start') start = clamp(t, 0, Math.max(0, end - MIN));
  else end = clamp(t, Math.min(info.duration, start + MIN), info.duration);
  video.currentTime = which === 'start' ? start : end;
  drawTimes();
}

function drag(element, move) {
  element.addEventListener('pointerdown', (down) => {
    if (down.button !== 0 || busy) return;
    const handler = move(down);
    if (!handler) return;
    down.preventDefault();
    down.stopPropagation();
    element.setPointerCapture(down.pointerId);
    handler(down);
    const up = () => {
      element.removeEventListener('pointermove', handler);
      element.removeEventListener('lostpointercapture', up);
    };
    element.addEventListener('pointermove', handler);
    element.addEventListener('lostpointercapture', up);
  });
}
const timeAt = (x) => {
  const r = track.getBoundingClientRect();
  return clamp((x - r.left) / r.width, 0, 1) * info.duration;
};
drag($('hStart'), () => (e) => setTime('start', timeAt(e.clientX)));
drag($('hEnd'), () => (e) => setTime('end', timeAt(e.clientX)));
drag(track, () => (e) => { video.currentTime = timeAt(e.clientX); });

for (const [id, which] of [['tStart', 'start'], ['tEnd', 'end']]) {
  $(id).onchange = () => {
    const t = parse($(id).value);
    if (t === null) drawTimes(); else setTime(which, t);
  };
  $(id).onkeydown = (e) => { if (e.key === 'Enter') $(id).blur(); };
}

function togglePlay() {
  if (!video.paused) return video.pause();
  if (video.currentTime < start || video.currentTime >= end - 0.05) video.currentTime = start;
  video.play();
}
$('play').onclick = togglePlay;
const icon = (button, name) => $(button).querySelector('use').setAttribute('href', `#i-${name}`);
video.onplay = () => { icon('play', 'pause'); tick(); };
video.onpause = () => { icon('play', 'play'); };
$('mute').onclick = () => {
  video.muted = !video.muted;
  icon('mute', video.muted ? 'muted' : 'sound');
};
video.ontimeupdate = () => { if (info) $('head').style.left = pct(video.currentTime); };
function tick() {
  if (video.paused) return;
  if (video.currentTime >= end) video.currentTime = start; // loop the selection
  $('head').style.left = pct(video.currentTime);
  drawResult();
  requestAnimationFrame(tick);
}

document.addEventListener('keydown', (e) => {
  if (!info || busy || e.target.tagName === 'INPUT') return;
  if (e.code === 'Space') togglePlay();
  else if (e.code === 'KeyI') setTime('start', video.currentTime);
  else if (e.code === 'KeyO') setTime('end', video.currentTime);
  else if (e.code === 'ArrowLeft' || e.code === 'ArrowRight') {
    const step = (e.code === 'ArrowLeft' ? -1 : 1) * (e.shiftKey ? 1 : 1 / 30);
    if (e.target.id === 'hStart') setTime('start', start + step);
    else if (e.target.id === 'hEnd') setTime('end', end + step);
    else video.currentTime = clamp(video.currentTime + step, 0, info.duration);
  } else return;
  e.preventDefault();
});

// ---------- Framing ----------
// The rectangle uses frame fractions (0..1). `shape` = width/height in those fractions.
function shape() {
  if (mode === 'zoom') return 1; // same aspect ratio as the original
  return ratio ? ratio / frameRatio() : 0;
}
function centered(size) {
  const s = shape();
  let w = size, h = size;
  if (s) { if (s > 1) h = w / s; else w = h * s; }
  return { x: (1 - w) / 2, y: (1 - h) / 2, w, h };
}
function drawBox() {
  box.hidden = !rect;
  overlay.classList.toggle('drawing', mode !== 'none');
  pip.hidden = !rect;
  if (!rect) return;
  Object.assign(box.style, {
    left: `${rect.x * 100}%`, top: `${rect.y * 100}%`,
    width: `${rect.w * 100}%`, height: `${rect.h * 100}%`,
  });
  // Keep the result window on the side away from the selection.
  pip.classList.toggle('left', rect.x + rect.w / 2 > 0.5);
  drawResult();
  describe();
}
// Live preview of what will be exported.
function drawResult() {
  if (!rect || !video.videoWidth) return;
  const aspect = mode === 'zoom' ? frameRatio() : (rect.w / rect.h) * frameRatio();
  const width = Math.round(Math.min(200, 130 * aspect));
  const height = Math.round(width / aspect);
  if (canvas.width !== width * 2 || canvas.height !== height * 2) {
    canvas.width = width * 2;
    canvas.height = height * 2;
    canvas.style.width = `${width}px`;
    canvas.style.height = `${height}px`;
  }
  const vw = video.videoWidth, vh = video.videoHeight;
  canvas.getContext('2d').drawImage(video, rect.x * vw, rect.y * vh, rect.w * vw, rect.h * vh, 0, 0, canvas.width, canvas.height);
}
// Wheel resizes the selection around its centre; double click resets it.
overlay.addEventListener('wheel', (e) => {
  if (!rect || busy) return;
  e.preventDefault();
  const factor = e.deltaY > 0 ? 1.06 : 1 / 1.06;
  const scale = clamp(factor, 0.08 / Math.min(rect.w, rect.h), 1 / Math.max(rect.w, rect.h));
  const w = rect.w * scale, h = rect.h * scale;
  rect = { x: clamp(rect.x + (rect.w - w) / 2, 0, 1 - w), y: clamp(rect.y + (rect.h - h) / 2, 0, 1 - h), w, h };
  drawBox();
}, { passive: false });
overlay.addEventListener('dblclick', () => {
  if (!rect || busy) return;
  rect = centered(mode === 'zoom' ? 0.5 : 0.9);
  drawBox();
});
// Rectangle from a fixed point (ax, ay) to the cursor, keeping the aspect ratio.
function fromAnchor(ax, ay, x, y) {
  const dx = x < ax ? -1 : 1, dy = y < ay ? -1 : 1;
  const maxW = dx < 0 ? ax : 1 - ax, maxH = dy < 0 ? ay : 1 - ay;
  let w = Math.min(Math.abs(x - ax), maxW), h = Math.min(Math.abs(y - ay), maxH);
  const s = shape();
  if (s) {
    w = Math.min(Math.max(w, h * s), maxW, maxH * s);
    h = w / s;
  }
  return { x: dx < 0 ? ax - w : ax, y: dy < 0 ? ay - h : ay, w, h };
}
drag(overlay, (down) => {
  if (mode === 'none') return null;
  const area = overlay.getBoundingClientRect();
  const at = (e) => [clamp((e.clientX - area.left) / area.width, 0, 1), clamp((e.clientY - area.top) / area.height, 0, 1)];
  const corner = down.target.dataset.h;
  if (down.target === box) {
    const [px, py] = at(down), from = { ...rect };
    return (e) => {
      const [x, y] = at(e);
      rect = { ...from, x: clamp(from.x + x - px, 0, 1 - from.w), y: clamp(from.y + y - py, 0, 1 - from.h) };
      drawBox();
    };
  }
  let ax, ay;
  if (corner) {
    ax = corner.includes('w') ? rect.x + rect.w : rect.x;
    ay = corner.includes('n') ? rect.y + rect.h : rect.y;
  } else {
    [ax, ay] = at(down);
  }
  const before = rect;
  return (e) => {
    const next = fromAnchor(ax, ay, ...at(e));
    rect = next.w > 0.04 && next.h > 0.04 ? next : before;
    drawBox();
  };
});

function mark(group, button) {
  for (const b of $(group).children) b.classList.toggle('on', b === button);
}
function setMode(next) {
  mode = next;
  mark('modes', document.querySelector(`[data-mode="${next}"]`));
  $('ratios').hidden = next !== 'crop';
  rect = next === 'none' ? null : centered(next === 'zoom' ? 0.5 : 0.8);
  drawBox();
  describe();
}
// Summary of the output: length, size and whether quality is untouched.
function describe() {
  const lossless = mode === 'none' && !$('exact').checked;
  $('exact').disabled = mode !== 'none';
  $('turbo').disabled = lossless || !!info?.ten_bit;
  if (!info) return;
  const even = (n) => Math.round(n) & ~1;
  const cropped = mode === 'crop' && rect;
  $('length').textContent = format(end - start);
  $('size').textContent = `${even(cropped ? rect.w * info.width : info.width)} × ${even(cropped ? rect.h * info.height : info.height)}`;
  $('badge').textContent = t(lossless ? 'lossless' : 'highQuality');
  $('badge').classList.toggle('lossless', lossless);
}
for (const b of $('modes').children) b.onclick = () => setMode(b.dataset.mode);
for (const b of $('ratios').children) b.onclick = () => {
  ratio = Number(b.dataset.ratio);
  mark('ratios', b);
  rect = centered(0.9);
  drawBox();
};
$('exact').onchange = describe;
$('turbo').onchange = () => localStorage.setItem('turbo', $('turbo').checked ? '1' : '');

// ---------- Export ----------
let taskStarted = 0;
function toast(text, { action, run, progress } = {}) {
  $('toast').hidden = false;
  $('msg').textContent = text;
  $('msg').style.flex = progress ? 'none' : '1';
  $('bar').hidden = $('percent').hidden = !progress;
  $('action').hidden = !action;
  $('action').textContent = action || '';
  $('action').onclick = run || null;
}
function hideToast() { $('toast').hidden = true; }
function showError(e) { toast(errorText(e), { action: t('ok'), run: hideToast }); }

function startTask(text) {
  busy = true;
  taskStarted = performance.now();
  $('export').disabled = true;
  document.querySelector('#bar i').style.width = '0';
  $('percent').textContent = '0%';
  toast(text, { progress: true, action: t('cancel'), run: () => invoke('cancel') });
}
function endTask() {
  busy = false;
  $('export').disabled = false;
}

listen('progress', ({ payload }) => {
  document.querySelector('#bar i').style.width = `${payload * 100}%`;
  const elapsed = (performance.now() - taskStarted) / 1000;
  let text = `${Math.round(payload * 100)}%`;
  if (elapsed > 3 && payload > 0.02) {
    const left = Math.ceil((elapsed / payload) * (1 - payload));
    text += ` · ${t('left', left < 60 ? `${left} s` : `${Math.ceil(left / 60)} min`)}`;
  }
  $('percent').textContent = text;
});

$('export').onclick = async () => {
  if (busy) return;
  video.pause();
  startTask(t('exporting'));
  try {
    const job = {
      start, end, crop: rect, zoom: mode === 'zoom',
      exact: $('exact').checked, turbo: !!gpu && $('turbo').checked,
    };
    const saved = await invoke('export', { path, job, suffix: t('suffix') });
    if (!saved) hideToast();
    else toast(t('saved', saved.split(/[\\/]/).pop()), {
      action: t('show'),
      run: () => { invoke('reveal', { path: saved }); hideToast(); },
    });
  } catch (e) {
    showError(e);
  } finally {
    endTask();
  }
};

// ---------- Start ----------
$('lang').onclick = () => {
  lang = lang === 'en' ? 'es' : 'en';
  localStorage.setItem('lang', lang);
  applyLanguage();
  describe();
  if (!busy) hideToast();
};
applyLanguage();
$('turbo').checked = localStorage.getItem('turbo') === '1';
invoke('gpu').then((name) => {
  gpu = name;
  $('turboLabel').hidden = !name;
});
invoke('initial_file').then((p) => { if (p) load(p); });
