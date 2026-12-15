'use strict';
const NS = 'http://www.w3.org/2000/svg';

/* ---- i18n: English is the source language; Indonesian is looked up in this table ---- */
const ID = {
  'Fit': 'Pas', 'Edit': 'Edit', 'Done': 'Selesai', 'Sign out': 'Keluar', 'Select': 'Pilih', 'Link': 'Link', '+ Label': '+ Label',
  'Map': 'Map', 'Rename': 'Ganti nama', 'Delete map': 'Hapus map', 'Background…': 'Background…', 'Remove BG': 'Hapus BG',
  'Monitors': 'Monitor', 'filter…': 'filter…', 'include monitors already on other maps': 'sertakan monitor yang sudah ada di map lain',
  'This map is empty': 'Peta masih kosong', 'Click Edit, then pick monitors from the list on the left.': 'Klik Edit, lalu pilih monitor dari daftar di kiri.',
  'Fit all nodes in view (F)': 'Muat semua node ke layar (F)', 'Select / move (V)': 'Pilih / geser (V)',
  'Click two nodes to add or remove a link (L)': 'Klik dua node untuk membuat atau menghapus link (L)',
  'saving…': 'menyimpan…', 'saved': 'tersimpan', 'FAILED — sign in again': 'GAGAL — login ulang', 'FAILED to save': 'GAGAL menyimpan',
  'FAILED — server unreachable': 'GAGAL — server tidak terjangkau', 'Failed': 'Gagal', 'live': 'live', 'offline': 'offline',
  'New map name': 'Nama map baru', 'Map name': 'Nama map', 'The last map cannot be deleted.': 'Map terakhir tidak bisa dihapus.',
  'Delete map "{0}" with its {1} nodes and background?\nThis cannot be undone.': 'Hapus map "{0}" beserta {1} node dan background-nya?\nTidak bisa dibatalkan.',
  'New map': 'Map baru', '+ map': '+ map', 'node': 'node', 'click to open in Uptime Kuma': 'klik untuk membuka di Uptime Kuma',
  '{0} available': '{0} tersedia', 'Add all to this map ({0})': 'Tambah semua ke map ini ({0})', '+{0} more': '+{0} lagi',
  'Node': 'Node', 'Monitor': 'Monitor', '(not in Kuma)': '(tidak ada di Kuma)', 'open in Kuma ↗': 'buka di Kuma ↗',
  'Label (empty = monitor name)': 'Label (kosong = nama monitor)', 'Label': 'Label', 'name': 'nama', 'Icon': 'Ikon',
  'Remove from map': 'Hapus dari map', 'Delete link': 'Hapus link', 'Help': 'Petunjuk',
  'Click a monitor in the left list to place it on this map.': 'Klik monitor di daftar kiri untuk menaruhnya di map ini.',
  'Drag a node to move it.': 'Geser node untuk memindah.', 'Link tool: click two nodes. Click again to remove.': 'Mode Link: klik dua node. Klik lagi untuk melepas.',
  'Del remove · V select · L link · F fit': 'Del hapus · V pilih · L link · F fit', 'Scroll = zoom, drag background = pan.': 'Scroll = zoom, geser latar = pan.',
  'Upload failed: ': 'Upload gagal: ', "Delete this map's background image?": 'Hapus gambar background map ini?',
  'all maps': 'semua map', 'Edit password': 'Password edit', 'Wrong password': 'Password salah',
};
const LANG = (() => {
  const q = new URLSearchParams(location.search).get('lang');   // ?lang=id or ?lang=en overrides and is remembered
  if (q) localStorage.setItem('kmlang', q);
  return localStorage.getItem('kmlang') || ((navigator.language || 'en').toLowerCase().startsWith('id') ? 'id' : 'en');
})();
const t = (s, ...v) => ((LANG === 'id' && ID[s]) || s).replace(/\{(\d+)\}/g, (_, i) => v[i]);
document.documentElement.lang = LANG;
if (LANG === 'id') {
  document.querySelectorAll('[data-i]').forEach(e => { e.textContent = t(e.textContent.trim()); });
  document.querySelectorAll('[data-it]').forEach(e => { e.title = t(e.title); });
  document.querySelectorAll('[data-ip]').forEach(e => { e.placeholder = t(e.placeholder); });
}
const $ = id => document.getElementById(id);
const NW = 120, NH = 78, PLATE = 42, SNAP = 10;   // kotak node; plate = ikon
const CY = PLATE / 2;                                // titik sambung link (relatif ke node)

// Ikon garis 24x24, digambar sendiri.
const ICONS = {
  server:  '<rect x="3" y="4" width="18" height="6"/><rect x="3" y="14" width="18" height="6"/><path d="M7 7h.01M7 17h.01M11 7h6M11 17h6"/>',
  router:  '<rect x="3" y="13" width="18" height="7"/><path d="M7 13V8M17 13V8M7 16.5h.01M11 16.5h.01"/>',
  switch:  '<rect x="2" y="8" width="20" height="8"/><path d="M6 11v2M10 11v2M14 11v2M18 11v2"/>',
  ap:      '<path d="M5 10a10 10 0 0 1 14 0M8 13a6 6 0 0 1 8 0"/><circle cx="12" cy="17" r="1.2"/><path d="M12 18.5V21"/>',
  pc:      '<rect x="3" y="4" width="18" height="12"/><path d="M8 20h8M12 16v4"/>',
  camera:  '<rect x="3" y="7" width="13" height="10"/><path d="M16 11l5-3v8l-5-3"/>',
  printer: '<path d="M7 9V4h10v5"/><rect x="3" y="9" width="18" height="8"/><rect x="7" y="14" width="10" height="6"/>',
  db:      '<ellipse cx="12" cy="6" rx="8" ry="3"/><path d="M4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3"/>',
  cloud:   '<path d="M7 18a4 4 0 0 1-.5-8A6 6 0 0 1 18 8.5 4.5 4.5 0 0 1 17.5 18z"/>',
  phone:   '<rect x="7" y="2" width="10" height="20"/><path d="M11 18h2"/>',
  firewall:'<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/>',
  generic: '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/>',
};
const ICON_NAMES = Object.keys(ICONS);
const iconOf = k => ICONS[k] ? k : 'generic';

// status Kuma: 0 down, 1 up, 2 pending, 3 maintenance
const CLS = {1: 'up', 0: 'down', 2: 'pend', 3: 'maint'};
const TXT = {1: 'UP', 0: 'DOWN', 2: 'PENDING', 3: 'MAINT'};

const S = {
  monitors: new Map(), maps: [], cur: Number(localStorage.getItem('kmcur')) || null, views: {}, bgKey: '', fitOnBg: false,
  kumaUrl: '', canEdit: false,
  edit: false, tool: 'select', sel: null, selType: null, linkFrom: null, focus: null,
  view: {x: 0, y: 0, k: 1}, bg: null, token: localStorage.getItem('kmtoken') || '', dirty: false,
};

// S.nodes / S.links selalu menunjuk ke map yang sedang dibuka
const EMPTY = {nodes: [], links: []};
const curMap = () => S.maps.find(m => m.id === S.cur) || S.maps[0] || EMPTY;
Object.defineProperty(S, 'nodes', {get: () => curMap().nodes, set: v => { curMap().nodes = v; }});
Object.defineProperty(S, 'links', {get: () => curMap().links, set: v => { curMap().links = v; }});
const uid = () => (crypto.randomUUID ? crypto.randomUUID() : Math.random().toString(36).slice(2) + Date.now());
const hdr = () => S.token ? {Authorization: 'Bearer ' + S.token} : {};
const snap = v => Math.round(v / SNAP) * SNAP;
function el(name, attrs = {}, parent) {
  const e = document.createElementNS(NS, name);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (parent) parent.appendChild(e);
  return e;
}
function h(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const k in props) k in e ? e[k] = props[k] : e.setAttribute(k, props[k]);
  for (const c of kids) e.append(c);
  return e;
}
const byId = id => S.nodes.find(n => n.id === id);
const mon = n => n.monitor_id != null ? S.monitors.get(n.monitor_id) : null;

// 'up' | 'down' | 'pend' | 'maint' | 'unk'
function stateOf(n) {
  if (n.monitor_id == null) return 'none';
  const m = mon(n);
  if (!m || !m.active || m.status == null) return 'unk';
  return CLS[m.status] || 'unk';
}
const nameOf = n => n.label || (mon(n) && mon(n).name) || (n.monitor_id != null ? '#' + n.monitor_id : 'label');

/* ---------------- data ---------------- */
const dirtyMaps = new Set();
async function load(first) {
  const res = await fetch('/api/state', {headers: hdr()});
  if (res.status === 401) { location.href = '/login.html'; return; }
  const d = await res.json();
  $('btn-logout').hidden = !d.login_enabled;
  S.kumaUrl = d.kuma_url; S.canEdit = d.can_edit;
  S.monitors = new Map(d.monitors.map(m => [m.id, m]));
  const old = new Map(S.maps.map(m => [m.id, m]));
  // maps with unsaved local edits are not overwritten
  S.maps = d.maps.map(m => dirtyMaps.has(m.id) && old.has(m.id) ? {...m, nodes: old.get(m.id).nodes, links: old.get(m.id).links} : m);
  if (!S.maps.some(m => m.id === S.cur)) { S.cur = S.maps[0].id; S.sel = S.selType = null; }
  setConn(d.connected);
  syncBg(first);
  render();
  if (first) fit();
}
function setConn(c) {
  const b = $('conn'); b.className = c ? 'ok' : 'bad';
  b.querySelector('span').textContent = c ? t('live') : t('offline');
}
function syncBg(forceFit) {
  const m = curMap(), key = `${m.id}:${m.bg_ver}:${m.has_bg}`;
  if (key === S.bgKey) return;
  S.bgKey = key;
  const img = $('bg');
  if (!m.has_bg) { S.bg = null; img.removeAttribute('href'); return; }
  const u = `/api/maps/${m.id}/background?v=${m.bg_ver}`, i = new Image();
  i.onload = () => {
    if (S.bgKey !== key) return;
    S.bg = {w: i.naturalWidth, h: i.naturalHeight};
    img.setAttribute('href', u); img.setAttribute('width', i.naturalWidth); img.setAttribute('height', i.naturalHeight);
    if (S.fitOnBg || forceFit) fit();
  };
  i.src = u;
}
let saveT;
function markDirty() {
  dirtyMaps.add(S.cur); S.dirty = true; $('saved').textContent = t('saving…');
  clearTimeout(saveT); saveT = setTimeout(flush, 500);
}
async function flush() {
  let fail = '';
  for (const id of [...dirtyMaps]) {
    const m = S.maps.find(x => x.id === id);
    if (!m) { dirtyMaps.delete(id); continue; }
    try {
      const r = await fetch(`/api/maps/${id}/layout`, {method: 'PUT', headers: {'Content-Type': 'application/json', ...hdr()}, body: JSON.stringify({nodes: m.nodes, links: m.links})});
      if (r.ok) dirtyMaps.delete(id); else fail = r.status === 401 ? t('FAILED — sign in again') : t('FAILED to save');
    } catch { fail = t('FAILED — server unreachable'); }
  }
  S.dirty = dirtyMaps.size > 0;
  $('saved').textContent = fail || t('saved');
}
async function api(method, url, body) {
  const r = await fetch(url, {method, headers: {...(body ? {'Content-Type': 'application/json'} : {}), ...hdr()}, body: body ? JSON.stringify(body) : undefined});
  if (!r.ok) { alert(await r.text() || (t('Failed') + ' (' + r.status + ')')); return null; }
  return r.status === 204 ? {} : r.json();
}

/* ---- map ---- */
function switchMap(id) {
  if (id === S.cur) return;
  S.views[S.cur] = {...S.view};
  S.cur = id; localStorage.setItem('kmcur', id);
  S.sel = S.selType = S.linkFrom = null; S.bg = null;
  syncBg(false);
  if (S.views[id]) { S.view = {...S.views[id]}; render(); } else { render(); fit(); S.fitOnBg = !!curMap().has_bg; }
}
async function newMap() {
  const name = prompt(t('New map name')); if (!name || !name.trim()) return;
  const r = await api('POST', '/api/maps', {name}); if (!r) return;
  await load(false); switchMap(r.id);
}
async function renameMap() {
  const m = curMap(), name = prompt(t('Map name'), m.name); if (!name || !name.trim() || name === m.name) return;
  if (await api('PUT', `/api/maps/${m.id}`, {name})) await load(false);
}
async function deleteMap() {
  const m = curMap();
  if (S.maps.length < 2) return alert(t('The last map cannot be deleted.'));
  if (!confirm(t('Delete map "{0}" with its {1} nodes and background?\nThis cannot be undone.', m.name, m.nodes.length))) return;
  dirtyMaps.delete(m.id);
  if (await api('DELETE', `/api/maps/${m.id}`)) await load(false);
}

/* ---------------- render ---------------- */
function applyView() {
  const {x, y, k} = S.view;
  $('world').setAttribute('transform', `translate(${x} ${y}) scale(${k})`);
  const g = $('svg').style; g.backgroundSize = `${20 * k}px ${20 * k}px`; g.backgroundPosition = `${x}px ${y}px`;
}
function render() {
  document.body.classList.toggle('edit', S.edit);
  $('stage').classList.toggle('tool-link', S.edit && S.tool === 'link');
  applyView(); renderTabs(); renderLinks(); renderNodes(); renderStats(); renderList(); renderDowns(); renderInspector();
  $('empty').hidden = S.nodes.length > 0;
}
const countDown = m => m.nodes.filter(n => stateOf(n) === 'down').length;
function renderTabs() {
  const box = $('tabs'); box.hidden = S.maps.length < 2 && !S.edit; box.replaceChildren();
  for (const m of S.maps) {
    const d = countDown(m);
    const b = h('button', {className: 'tab' + (m.id === S.cur ? ' on' : ''), title: m.name}, m.name);
    if (d) b.append(h('i', {className: 'cnt'}, String(d)));
    b.onclick = () => switchMap(m.id); box.append(b);
  }
  if (S.edit) { const a = h('button', {className: 'tab add', title: t('New map')}, t('+ map')); a.onclick = newMap; box.append(a); }
}
function renderStats() {
  let up = 0, down = 0;
  for (const n of S.nodes) { const s = stateOf(n); if (s === 'up') up++; else if (s === 'down') down++; }
  const box = $('stats'); box.replaceChildren();
  const add = (v, t, c) => box.append(h('span', {className: c || ''}, h('b', {}, String(v)), ' ' + t));
  add(S.nodes.length, t('node')); add(up, 'up'); add(down, 'down', 'd');
}
function endpoints(l) {
  const a = byId(l.a), b = byId(l.b); if (!a || !b) return null;
  return {a, b, x1: a.x + NW / 2, y1: a.y + CY, x2: b.x + NW / 2, y2: b.y + CY};
}
function renderLinks() {
  const g = $('links'); g.replaceChildren();
  for (const l of S.links) {
    const e = endpoints(l); if (!e) continue;
    const down = stateOf(e.a) === 'down' || stateOf(e.b) === 'down';
    const sel = S.selType === 'link' && S.sel === l.id;
    el('line', {x1: e.x1, y1: e.y1, x2: e.x2, y2: e.y2, class: 'link' + (down ? ' down' : '') + (sel ? ' sel' : '')}, g);
    const hit = el('line', {x1: e.x1, y1: e.y1, x2: e.x2, y2: e.y2, class: 'linkhit'}, g);
    hit.addEventListener('pointerdown', ev => { if (!S.edit) return; ev.stopPropagation(); select('link', l.id); });
  }
}
function clip(s, n) { return s.length > n ? s.slice(0, n - 1) + '…' : s; }
function renderNodes() {
  const g = $('nodes'); g.replaceChildren();
  for (const n of S.nodes) {
    const st = stateOf(n), m = mon(n);
    const cls = 'node s-' + st + (S.selType === 'node' && S.sel === n.id ? ' sel' : '') + (S.linkFrom === n.id ? ' sel' : '') + (S.focus === n.id ? ' focus' : '');
    const grp = el('g', {class: cls, transform: `translate(${n.x} ${n.y})`, 'data-id': n.id}, g);
    el('rect', {class: 'hit', width: NW, height: NH}, grp);
    el('rect', {class: 'plate', x: NW / 2 - PLATE / 2, y: 0, width: PLATE, height: PLATE}, grp);
    const ico = el('g', {class: 'ico', transform: `translate(${NW / 2 - 14} 7) scale(${28 / 24})`}, grp);
    ico.innerHTML = ICONS[iconOf(n.icon)]; // string statis dari tabel ICONS
    if (st !== 'none') el('rect', {class: 'badge ' + st, x: NW / 2 + PLATE / 2 - 7, y: -5, width: 12, height: 12}, grp);
    el('text', {class: 'name', x: NW / 2, y: PLATE + 15}, grp).textContent = clip(nameOf(n), 18);
    let sub = '';
    if (st === 'up' && m.ping != null) sub = Math.round(m.ping) + ' ms';
    else if (st === 'down' || st === 'pend' || st === 'maint') sub = TXT[m.status];
    else if (st === 'unk') sub = m && !m.active ? 'paused' : 'n/a';
    el('text', {class: 'sub', x: NW / 2, y: PLATE + 28}, grp).textContent = sub;
    grp.addEventListener('pointerdown', e => nodeDown(e, n));
    grp.addEventListener('pointerenter', e => showTip(e, n));
    grp.addEventListener('pointermove', moveTip);
    grp.addEventListener('pointerleave', () => $('tip').hidden = true);
  }
}
function showTip(e, n) {
  const t = $('tip'), m = mon(n); t.replaceChildren();
  t.append(h('div', {}, nameOf(n)));
  if (n.monitor_id != null) {
    const st = stateOf(n);
    t.append(h('div', {}, (m && m.status != null && m.active ? TXT[m.status] : st === 'unk' ? 'n/a' : '') + (m && m.ping != null && m.status === 1 ? ` · ${Math.round(m.ping)} ms` : '')));
    if (m && m.msg) t.append(h('div', {}, m.msg));
    if (!S.edit && S.kumaUrl) t.append(h('div', {}, t('click to open in Uptime Kuma')));
  }
  t.hidden = false; moveTip(e);
}
function moveTip(e) { const r = $('stage').getBoundingClientRect(), t = $('tip'); t.style.left = (e.clientX - r.left + 14) + 'px'; t.style.top = (e.clientY - r.top + 14) + 'px'; }

function monitorItem(m, onclick) {
  const st = !m.active || m.status == null ? 'unk' : CLS[m.status] || 'unk';
  const d = h('div', {className: 'item', title: m.name}, h('i', {className: 'sq ' + st}), h('span', {}, m.name), h('em', {}, m.type));
  d.onclick = onclick; return d;
}
function unplaced() {
  const scope = $('chk-all').checked ? S.nodes : S.maps.flatMap(m => m.nodes);
  const used = new Set(scope.map(n => n.monitor_id)); return [...S.monitors.values()].filter(m => !used.has(m.id)).sort((a, b) => a.name.localeCompare(b.name)); }
function renderList() {
  if (!S.edit) return;
  const q = $('search').value.toLowerCase(), all = unplaced(), box = $('list');
  box.replaceChildren();
  for (const m of all) if (!q || m.name.toLowerCase().includes(q)) box.append(monitorItem(m, () => addMonitor(m)));
  $('side-count').textContent = t('{0} available', all.length);
  const b = $('btn-all'); b.textContent = t('Add all to this map ({0})', all.length); b.disabled = !all.length;
}
function renderDowns() {
  const box = $('downs'), multi = S.maps.length > 1;
  const d = S.maps.flatMap(m => m.nodes.filter(n => stateOf(n) === 'down').map(n => ({n, m})));
  box.hidden = !d.length; if (!d.length) return;
  box.replaceChildren(h('div', {className: 'ph'}, h('span', {}, multi ? 'DOWN · ' + t('all maps') : 'DOWN'), h('span', {}, String(d.length))));
  for (const {n, m} of d.slice(0, 8)) {
    const it = h('div', {className: 'item', title: m.name}, h('i', {className: 'sq down'}), h('span', {}, nameOf(n)), multi ? h('em', {}, m.name) : '');
    it.onclick = () => { switchMap(m.id); focusNode(n); }; box.append(it);
  }
  if (d.length > 8) box.append(h('div', {className: 'item'}, h('em', {}, t('+{0} more', d.length - 8))));
}
function renderInspector() {
  const box = $('insp'); box.hidden = !S.edit; if (!S.edit) return;
  box.replaceChildren();
  const n = S.selType === 'node' ? byId(S.sel) : null;
  if (n) {
    const m = mon(n);
    box.append(h('div', {className: 'ph'}, t('Node')));
    if (n.monitor_id != null) {
      box.append(h('div', {className: 'f'}, h('label', {}, t('Monitor')), h('div', {}, m ? m.name : t('(not in Kuma)')),
        S.kumaUrl ? h('a', {href: `${S.kumaUrl}/dashboard/${n.monitor_id}`, target: '_blank', rel: 'noopener'}, t('open in Kuma ↗')) : ''));
    }
    const inp = h('input', {value: n.label, placeholder: m ? m.name : t('name'), spellcheck: false, id: 'in-label'});
    inp.oninput = () => { n.label = inp.value; markDirty(); renderNodes(); renderDowns(); };
    box.append(h('div', {className: 'f'}, h('label', {}, n.monitor_id != null ? t('Label (empty = monitor name)') : t('Label')), inp));
    const grid = h('div', {className: 'icons'});
    for (const k of ICON_NAMES) {
      const b = h('button', {title: k, className: iconOf(n.icon) === k ? 'on' : ''});
      const s = document.createElementNS(NS, 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.innerHTML = ICONS[k]; b.append(s);
      b.onclick = () => { n.icon = k; markDirty(); render(); };
      grid.append(b);
    }
    box.append(h('div', {className: 'f'}, h('label', {}, t('Icon')), grid));
    const del = h('button', {className: 'danger'}, t('Remove from map')); del.onclick = deleteSel; box.append(del);
  } else if (S.selType === 'link') {
    const l = S.links.find(x => x.id === S.sel), a = l && byId(l.a), b = l && byId(l.b);
    box.append(h('div', {className: 'ph'}, t('Link')), h('div', {className: 'f kv'}, `${a ? nameOf(a) : '?'} — ${b ? nameOf(b) : '?'}`));
    const del = h('button', {className: 'danger'}, t('Delete link')); del.onclick = deleteSel; box.append(del);
  } else {
    box.append(h('div', {className: 'ph'}, t('Help')), h('div', {className: 'hint'},
      t('Click a monitor in the left list to place it on this map.'), h('br'), t('Drag a node to move it.'), h('br'),
      t('Link tool: click two nodes. Click again to remove.'), h('br'), t('Del remove · V select · L link · F fit'), h('br'), t('Scroll = zoom, drag background = pan.')));
  }
}

/* ---------------- interaksi ---------------- */
function select(type, id) { S.selType = type; S.sel = id; render(); }
function toWorld(e) { const r = $('svg').getBoundingClientRect(); return {x: (e.clientX - r.left - S.view.x) / S.view.k, y: (e.clientY - r.top - S.view.y) / S.view.k}; }

function nodeDown(e, n) {
  e.stopPropagation();
  if (!S.edit) { if (n.monitor_id != null && S.kumaUrl) window.open(`${S.kumaUrl}/dashboard/${n.monitor_id}`, '_blank', 'noopener'); return; }
  if (S.tool === 'link') {
    if (!S.linkFrom) { S.linkFrom = n.id; renderNodes(); return; }
    if (S.linkFrom !== n.id) {
      const i = S.links.findIndex(l => (l.a === S.linkFrom && l.b === n.id) || (l.a === n.id && l.b === S.linkFrom));
      if (i >= 0) S.links.splice(i, 1); else S.links.push({id: uid(), a: S.linkFrom, b: n.id});
      markDirty();
    }
    S.linkFrom = null; render(); return;
  }
  select('node', n.id);
  const p0 = toWorld(e), ox = n.x, oy = n.y; let moved = false;
  const mv = ev => {
    const p = toWorld(ev); n.x = snap(ox + p.x - p0.x); n.y = snap(oy + p.y - p0.y); moved = true; renderLinks();
    const g = document.querySelector(`.node[data-id="${n.id}"]`); if (g) g.setAttribute('transform', `translate(${n.x} ${n.y})`);
  };
  const up = () => { removeEventListener('pointermove', mv); removeEventListener('pointerup', up); if (moved) markDirty(); };
  addEventListener('pointermove', mv); addEventListener('pointerup', up);
}

const svg = $('svg');
svg.addEventListener('pointerdown', e => {
  S.sel = null; S.selType = null; S.linkFrom = null; svg.classList.add('pan');
  const sx = e.clientX, sy = e.clientY, vx = S.view.x, vy = S.view.y; let moved = false;
  const mv = ev => { moved = true; S.view.x = vx + ev.clientX - sx; S.view.y = vy + ev.clientY - sy; applyView(); };
  const up = () => { svg.classList.remove('pan'); removeEventListener('pointermove', mv); removeEventListener('pointerup', up); render(); };
  addEventListener('pointermove', mv); addEventListener('pointerup', up);
});
svg.addEventListener('wheel', e => {
  e.preventDefault();
  const r = svg.getBoundingClientRect(), mx = e.clientX - r.left, my = e.clientY - r.top;
  const k = Math.min(4, Math.max(0.1, S.view.k * (e.deltaY < 0 ? 1.1 : 1 / 1.1)));
  S.view.x = mx - (mx - S.view.x) * k / S.view.k; S.view.y = my - (my - S.view.y) * k / S.view.k; S.view.k = k; applyView();
}, {passive: false});

addEventListener('keydown', e => {
  if (e.target.matches('input,textarea,select')) return;
  const k = e.key.toLowerCase();
  if (k === 'f') fit();
  if (!S.edit) return;
  if (k === 'v') setTool('select');
  else if (k === 'l') setTool('link');
  else if (k === 'escape') { S.linkFrom = null; S.sel = S.selType = null; render(); }
  else if (k === 'delete' || k === 'backspace') deleteSel();
});

function fit() {
  S.fitOnBg = false;
  const r = svg.getBoundingClientRect();
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const n of S.nodes) { x0 = Math.min(x0, n.x); y0 = Math.min(y0, n.y); x1 = Math.max(x1, n.x + NW); y1 = Math.max(y1, n.y + NH); }
  if (S.bg) { x0 = Math.min(x0, 0); y0 = Math.min(y0, 0); x1 = Math.max(x1, S.bg.w); y1 = Math.max(y1, S.bg.h); }
  if (!isFinite(x0)) { S.view = {x: 60, y: 60, k: 1}; return render(); }
  // keep clear of the bottom overlays (DOWN panel, legend) so no node ends up underneath them
  const bottom = 56 + ($('downs').hidden ? 0 : $('downs').offsetHeight - 24);
  const availH = r.height - bottom, w = x1 - x0, hh = y1 - y0, k = Math.min(1.1, (r.width - 80) / w, (availH - 40) / hh);
  S.view = {k, x: (r.width - w * k) / 2 - x0 * k, y: (availH - hh * k) / 2 - y0 * k}; render();
}
function focusNode(n) {
  const r = svg.getBoundingClientRect(), k = Math.max(S.view.k, 0.8);
  S.view = {k, x: r.width / 2 - (n.x + NW / 2) * k, y: r.height / 2 - (n.y + CY) * k};
  S.focus = n.id; render(); setTimeout(() => { S.focus = null; renderNodes(); }, 2000);
}
function viewCenter() { const r = svg.getBoundingClientRect(); return {x: (r.width / 2 - S.view.x) / S.view.k, y: (r.height / 2 - S.view.y) / S.view.k}; }
function addNode(o) {
  const c = viewCenter(), j = (S.nodes.length % 8) * SNAP * 2;
  const n = {id: uid(), monitor_id: null, label: '', icon: 'server', ...o, x: snap(c.x - NW / 2 + j), y: snap(c.y - NH / 2 + j)};
  S.nodes.push(n); markDirty(); select('node', n.id); return n;
}
function addMonitor(m) { addNode({monitor_id: m.id, icon: m.type === 'group' ? 'cloud' : 'server'}); }
function addAll() {
  const list = unplaced(); if (!list.length) return;
  let bottom = 0; for (const n of S.nodes) bottom = Math.max(bottom, n.y + NH);
  const top = S.nodes.length ? snap(bottom + 60) : 40, cols = Math.ceil(Math.sqrt(list.length * 1.6));
  list.forEach((m, i) => S.nodes.push({id: uid(), monitor_id: m.id, label: '', icon: m.type === 'group' ? 'cloud' : 'server', x: 40 + (i % cols) * (NW + 20), y: top + Math.floor(i / cols) * (NH + 20)}));
  markDirty(); render(); fit();
}
function deleteSel() {
  if (S.selType === 'node') { S.links = S.links.filter(l => l.a !== S.sel && l.b !== S.sel); S.nodes = S.nodes.filter(n => n.id !== S.sel); }
  else if (S.selType === 'link') S.links = S.links.filter(l => l.id !== S.sel);
  else return;
  S.sel = S.selType = null; markDirty(); render();
}
function setTool(t) {
  S.tool = t; S.linkFrom = null;
  $('tool-select').classList.toggle('on', t === 'select'); $('tool-link').classList.toggle('on', t === 'link'); render();
}

/* ---------------- toolbar ---------------- */
$('tool-select').onclick = () => setTool('select');
$('tool-link').onclick = () => setTool('link');
$('btn-label').onclick = () => { addNode({label: t('Label'), icon: 'generic'}); const i = $('in-label'); if (i) { i.focus(); i.select(); } };
$('btn-fit').onclick = fit;
$('btn-logout').onclick = async () => { await fetch('/api/auth/logout', {method: 'POST'}); location.href = '/login.html'; };
$('btn-all').onclick = addAll;
$('search').oninput = renderList;
$('btn-map-rename').onclick = renameMap;
$('btn-map-del').onclick = deleteMap;
$('chk-all').onchange = renderList;
$('btn-bg').onclick = () => $('file-bg').click();
$('file-bg').onchange = async e => {
  const f = e.target.files[0]; if (!f) return;
  const r = await fetch(`/api/maps/${S.cur}/background`, {method: 'PUT', headers: {'Content-Type': f.type, ...hdr()}, body: f});
  if (!r.ok) alert(t('Upload failed: ') + await r.text());
  e.target.value = '';
};
$('btn-bg-del').onclick = async () => { if (curMap().has_bg && confirm(t("Delete this map's background image?"))) await fetch(`/api/maps/${S.cur}/background`, {method: 'DELETE', headers: hdr()}); };
$('btn-edit').onclick = async () => {
  if (!S.edit) {
    if (!S.canEdit) {
      const pw = prompt(t('Edit password')); if (pw == null) return;
      const r = await fetch('/api/login', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({password: pw})});
      if (!r.ok) return alert(t('Wrong password'));
      S.token = (await r.json()).token; localStorage.setItem('kmtoken', S.token); S.canEdit = true;
    }
    S.edit = true;
  } else { S.edit = false; S.tool = 'select'; S.linkFrom = null; S.sel = S.selType = null; }
  $('btn-edit').classList.toggle('on', S.edit); $('btn-edit').textContent = S.edit ? t('Done') : t('Edit');
  $('toolbar').hidden = !S.edit; $('side').hidden = !S.edit;
  $('tool-select').classList.add('on'); $('tool-link').classList.remove('on');
  render();
};

/* ---------------- live ---------------- */
function connectEvents() {
  const es = new EventSource('/api/events');
  es.onopen = () => load(false);
  es.onmessage = ev => {
    const m = JSON.parse(ev.data);
    if (m.type === 'monitor') { S.monitors.set(m.monitor.id, m.monitor); renderNodes(); renderLinks(); renderStats(); renderTabs(); renderDowns(); if (S.edit) renderList(); }
    else if (m.type === 'monitors') { S.monitors = new Map(m.monitors.map(x => [x.id, x])); render(); }
    else if (m.type === 'maps') load(false);
    else if (m.type === 'conn') setConn(m.connected);
  };
}
load(true).then(connectEvents);
addEventListener('resize', applyView);
