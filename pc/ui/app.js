const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (selector, root = document) => root.querySelector(selector);

let state = null;
let text = TEXT.en;
let showCode = false;
let copied = false;
/** Smoothed delay of each phone: one reading jumps by the length of an audio packet. */
const delays = new Map();

function element(tag, className, ...children) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  node.append(...children);
  return node;
}

function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#${name}`);
  svg.append(use);
  return svg;
}

const number = (value, digits) =>
  value.toLocaleString(state.settings.language, { minimumFractionDigits: digits, maximumFractionDigits: digits });
const milliseconds = (value, digits = 1) => (value < 0 ? '–' : `${number(value, digits)} ${text.ms}`);

function duration(seconds) {
  const two = (n) => String(n).padStart(2, '0');
  const [h, m, s] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60];
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

function verdict(ms) {
  if (ms <= 45) return text.great;
  if (ms <= 125) return text.good;
  return text.long;
}

function smoothDelay(phone) {
  const now = phone.report?.latencyMs ?? -1;
  if (now < 0 || phone.report.paused) return null;
  const old = delays.get(phone.ip);
  const next = old === undefined || Math.abs(old - now) > 30 ? now : old * 0.8 + now * 0.2;
  delays.set(phone.ip, next);
  return next;
}

const nameOf = (phone) => phone.name || (phone.browser ? text.browser : text.phone);

const stop = (symbol, name) => element('div', 'stop', icon(symbol), element('b', '', name));
const leg = (what, ms) =>
  element('div', 'leg', element('i'), element('span', 'dim', what), element('b', '', ms === null ? '–' : milliseconds(ms, 0)));

/** Where the sound travels and what each part of the way costs. */
function route(phone, delay) {
  const card = element('div', 'card route', stop('pc', state.computer));
  const report = phone.report;
  if (!report) {
    card.append(element('div', 'leg', element('i')), stop('phone', nameOf(phone)));
    return card;
  }
  // Rounded once, so that the parts always add up to the total above.
  const output = Math.round(report.outputMs);
  const kind = ['speaker', 'bluetooth', 'headphones'].includes(report.outputKind) ? report.outputKind : 'speaker';
  card.append(
    leg(text.network, delay === null ? null : Math.max(0, Math.round(delay) - output)),
    stop('phone', nameOf(phone)),
    leg(kind === 'bluetooth' ? text.bluetooth : text.output, output),
    stop(kind, report.outputKind === 'speaker' ? text.speaker : report.output || text.output),
  );
  return card;
}

function statistics(phone) {
  const report = phone.report;
  const rows = [[text.connectedFor, duration(phone.connectedSeconds)]];
  if (report) {
    rows.push(
      [text.rtt, milliseconds(report.rttMs)],
      [text.jitter, milliseconds(report.jitterMs)],
      [text.buffer, milliseconds(report.bufferMs)],
      [text.underruns, String(report.underruns)],
      [text.lost, milliseconds(report.lostMs, 0)],
    );
  }
  if (state.sampleRate) rows.push([text.format, text.formatValue(number(state.sampleRate / 1000, state.sampleRate % 1000 ? 1 : 0))]);
  return element('dl', '', ...rows.map(([name, value]) => element('div', '', element('dt', '', name), element('dd', '', value))));
}

function phoneView(phone) {
  const delay = smoothDelay(phone);
  let [title, note] = [text.connected, phone.browser ? text.inBrowser : text.oldApp];
  if (phone.report?.paused) [title, note] = [text.paused, state.settings.playOnPc ? '' : text.pausedNote];
  else if (phone.report) [title, note] = delay === null ? ['–', text.measuring] : [milliseconds(delay, 0), verdict(delay)];
  return element(
    'article',
    '',
    element('p', phone.report ? 'delay' : 'delay words', title),
    element('p', 'dim centered', note),
    route(phone, delay),
    statistics(phone),
  );
}

function lastSeen(seconds) {
  const date = new Date(seconds * 1000);
  const today = date.toDateString() === new Date().toDateString();
  return date.toLocaleString(
    state.settings.language,
    today ? { hour: '2-digit', minute: '2-digit' } : { day: 'numeric', month: 'short' },
  );
}

function render() {
  const { settings, phones } = state;
  text = TEXT[settings.language];
  document.documentElement.lang = settings.language;
  document.documentElement.dataset.theme = settings.theme;
  for (const node of document.querySelectorAll('[data-text]')) node.textContent = text[node.dataset.text];
  for (const node of document.querySelectorAll('[data-title]')) {
    node.setAttribute('aria-label', text[node.dataset.title]);
    if (node.tagName === 'BUTTON') node.title = text[node.dataset.title];
  }

  const problem = state.portBusy ? text.portBusy : state.ip ? '' : text.offline;
  $('#problem').textContent = problem;
  $('#problem').hidden = problem === '';

  const connected = phones.length > 0;
  if (!connected) showCode = false;
  for (const ip of delays.keys()) if (!phones.some((p) => p.ip === ip)) delays.delete(ip);
  $('#phones').hidden = !connected;
  $('#phones').replaceChildren(...phones.map(phoneView));
  $('#another').hidden = !connected;
  $('#another').textContent = showCode ? text.hideCode : text.another;
  $('#another').setAttribute('aria-expanded', String(showCode));

  $('#pair').hidden = problem !== '' || (connected && !showCode);
  $('#computer').textContent = state.computer;
  $('#ip').textContent = state.ip ?? '';
  $('#copy').textContent = copied ? text.copied : text.copy;
  $('#qr').setAttribute('viewBox', `-3 -3 ${state.qrSize + 6} ${state.qrSize + 6}`);
  if ($('#qr path').getAttribute('d') !== state.qrPath) $('#qr path').setAttribute('d', state.qrPath);

  $('#recent').hidden = connected || settings.recent.length === 0;
  $('#recent ul').replaceChildren(
    ...settings.recent.map((phone) =>
      element(
        'li',
        '',
        icon('phone'),
        element('div', '', element('b', '', phone.name || text.phone), element('span', 'dim', phone.ip)),
        element('span', 'dim', lastSeen(phone.lastSeen)),
      ),
    ),
  );

  $('#playOnPc').checked = settings.playOnPc;
  $('#autostart').checked = state.autostart;
  $(`#theme [value=${settings.theme}]`).checked = true;
  $(`#language [value=${settings.language}]`).checked = true;
  $('#version').textContent = `v${state.version}`;
}

async function refresh() {
  state = await invoke('snapshot');
  render();
}

$('#hide').onclick = () => invoke('hide');
$('#quit').onclick = () => invoke('quit');
$('#another').onclick = () => {
  showCode = !showCode;
  render();
};
$('#copy').onclick = async () => {
  await navigator.clipboard.writeText(state.link);
  copied = true;
  render();
  setTimeout(() => {
    copied = false;
    render();
  }, 2000);
};
$('#playOnPc').onchange = (e) => invoke('set_play_on_pc', { on: e.target.checked }).then(refresh);
$('#autostart').onchange = (e) => invoke('set_autostart', { on: e.target.checked }).finally(refresh);
$('#theme').onchange = (e) => invoke('set_theme', { theme: e.target.value }).then(refresh);
$('#language').onchange = (e) => invoke('set_language', { language: e.target.value }).then(refresh);
addEventListener('keydown', (e) => {
  if (e.key === 'Escape') invoke('hide');
});
addEventListener('contextmenu', (e) => e.preventDefault());

listen('snapshot', (event) => {
  state = event.payload;
  render();
});
// The rings follow the loudness: quick to rise, slow to fall.
let shown = 0;
listen('level', (event) => {
  shown = Math.max(Math.sqrt(event.payload), shown * 0.8);
  $('#mark').style.setProperty('--level', state?.phones.length ? shown.toFixed(3) : 0);
});
new ResizeObserver(() => invoke('fit', { height: Math.ceil($('#panel').offsetHeight) })).observe($('#panel'));
refresh();
