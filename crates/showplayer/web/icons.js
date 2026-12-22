// Monochrome line icons (24 × 24 grid, 1.75 px stroke, drawn in the current text colour).
// Icon('name') → <svg> element · Icon.html('name') → markup string · Icon.label('name', text) → icon + text.
(function () {
  const P = {
    // cue types
    video: '<rect x="3" y="5" width="18" height="14" rx="1.5"/><path d="M7 5v14M17 5v14M3 9h4M3 15h4M17 9h4M17 15h4"/>',
    audio: '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>',
    image: '<rect x="3" y="4.5" width="18" height="15" rx="1.5"/><circle cx="8.5" cy="9.5" r="1.6"/><path d="M3.5 17.5l5-5 4 4 2.5-2.5 5.5 5"/>',
    text: '<path d="M5 6.5V5h14v1.5M12 5v14M9 19h6"/>',
    timer: '<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6.5 10v4M9 10v4M11.5 11v.01M11.5 13v.01M14 10h3v2h-3v2h3"/>',
    fade: '<path d="M3 6h3l12 12h3"/><path d="M3 18h18" opacity=".45"/>',
    wait: '<circle cx="12" cy="13" r="7.5"/><path d="M12 9v4l2.5 2.5M9.5 3h5M12 3v2.5"/>',
    group: '<path d="M3 7.5V18a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1V9a1 1 0 0 0-1-1h-8L10 5.5H4a1 1 0 0 0-1 1z"/>',
    start: '<path d="M7 4.5v15l12-7.5z"/>',
    stop: '<rect x="6" y="6" width="12" height="12" rx="1"/>',
    pause: '<path d="M8 5v14M16 5v14"/>',
    devamp: '<path d="M17 7H8a4 4 0 0 0 0 8h3"/><path d="M14 4l3 3-3 3"/><path d="M15 15h6M18 12l3 3-3 3"/>',
    script: '<path d="M8 6l-5 6 5 6M16 6l5 6-5 6M14 4l-4 16"/>',
    light: '<path d="M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z"/>',
    network: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
    midi: '<circle cx="12" cy="12" r="8"/><circle cx="8.5" cy="11" r="1"/><circle cx="12" cy="8" r="1"/><circle cx="15.5" cy="11" r="1"/><path d="M10 16h4"/>',
    arm: '<circle cx="12" cy="12" r="7"/><path d="M9 12l2 2 4-4"/>',
    disarm: '<circle cx="12" cy="12" r="7"/><path d="M7 17L17 7"/>',
    load: '<path d="M12 4v10"/><path d="M8 10l4 4 4-4"/><path d="M5 19h14"/>',
    retarget: '<circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="2"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>',
    reset: '<path d="M5 12a7 7 0 1 0 2.2-5.1"/><path d="M5 4v4h4"/>',
    goto: '<path d="M5 4v6a4 4 0 0 0 4 4h10"/><path d="M15 10l4 4-4 4"/>',
    memo: '<path d="M6 3.5h9l4 4V20a.5.5 0 0 1-.5.5h-12A.5.5 0 0 1 6 20z"/><path d="M15 3.5V8h4M9 12h6M9 15.5h6"/>',
    // actions
    plus: '<path d="M12 5v14M5 12h14"/>',
    copy: '<rect x="8" y="8" width="12" height="12" rx="1.5"/><path d="M16 8V5.5A1.5 1.5 0 0 0 14.5 4h-9A1.5 1.5 0 0 0 4 5.5v9A1.5 1.5 0 0 0 5.5 16H8"/>',
    paste: '<path d="M9 4.5h6v3H9z"/><path d="M15 6h2.5A1.5 1.5 0 0 1 19 7.5v11a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 18.5v-11A1.5 1.5 0 0 1 6.5 6H9"/>',
    stack: '<path d="M12 4l8.5 4.5L12 13 3.5 8.5z"/><path d="M3.5 12.5L12 17l8.5-4.5M3.5 16.5L12 21l8.5-4.5"/>',
    trash: '<path d="M4 7h16M10 11v6M14 11v6M5.5 7l1 12a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1l1-12M9 7V4.5h6V7"/>',
    monitor: '<rect x="3" y="4" width="18" height="12.5" rx="1.5"/><path d="M8.5 20h7M12 16.5V20"/>',
    tools: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/><path d="M4 12h6M14 12h6"/><circle cx="12" cy="12" r="2"/>',
    help: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 17v.01"/>',
    list: '<path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01"/>',
    grid: '<rect x="4" y="4" width="6.5" height="6.5" rx="1"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1"/>',
    gear: '<circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M4.2 7l2.6 1.5M17.2 15.5l2.6 1.5M4.2 17l2.6-1.5M17.2 8.5L19.8 7"/><circle cx="12" cy="12" r="6.5"/>',
    reset: '<path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3L4.5 9"/><path d="M4.5 4.5V9H9"/>',
    loop: '<path d="M17 4l3 3-3 3"/><path d="M20 7H8a4 4 0 0 0-4 4v1M7 20l-3-3 3-3"/><path d="M4 17h12a4 4 0 0 0 4-4v-1"/>',
    popout: '<path d="M14 4h6v6M20 4l-8 8"/><path d="M18 14v4.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 4 18.5v-11A1.5 1.5 0 0 1 5.5 6H10"/>',
    power: '<path d="M12 3.5v8"/><path d="M7 6.5a7.5 7.5 0 1 0 10 0"/>',
    pencil: '<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/>',
    headphones: '<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3.5" y="14" width="4" height="6" rx="1"/><rect x="16.5" y="14" width="4" height="6" rx="1"/>',
    link: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.3-4.3"/>',
    lifebuoy: '<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="3.5"/><path d="M6 6l3.5 3.5M14.5 14.5L18 18M18 6l-3.5 3.5M9.5 14.5L6 18"/>',
    history: '<path d="M12 8v4l3 2"/><path d="M3.5 12a8.5 8.5 0 1 0 2.5-6L3.5 8.5"/><path d="M3.5 4v4.5H8"/>',
    folder: '<path d="M3 7V18a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1V9a1 1 0 0 0-1-1h-8L10 5.5H4a1 1 0 0 0-1 1.5z"/><path d="M3 11h18"/>',
    filePlus: '<path d="M6 3.5h8l4 4V20a.5.5 0 0 1-.5.5h-11A.5.5 0 0 1 6 20z"/><path d="M14 3.5V8h4M12 11v6M9 14h6"/>',
    skipBack: '<path d="M6 5v14M19 5.5v13L9 12z"/>',
    stepBack: '<path d="M7 5v14M18 5.5v13l-9-6.5z"/>',
    stepFwd: '<path d="M17 5v14M6 5.5v13l9-6.5z"/>',
    sideLeft: '<rect x="3.5" y="4.5" width="17" height="15" rx="1.5"/><path d="M9 4.5v15"/>',
    sideRight: '<rect x="3.5" y="4.5" width="17" height="15" rx="1.5"/><path d="M15 4.5v15"/>',
    panelBottom: '<rect x="3.5" y="4.5" width="17" height="15" rx="1.5"/><path d="M3.5 14h17"/>',
    waveform: '<path d="M3 12h2M7 8v8M10 5v14M13 9v6M16 7v10M19 10.5v3M21 12h.01"/>',
    pip: '<rect x="3" y="4.5" width="18" height="15" rx="1.5"/><rect x="11.5" y="11" width="7" height="6" rx="1"/>',
    target: '<circle cx="12" cy="12" r="7"/><path d="M12 2.5v4M12 17.5v4M2.5 12h4M17.5 12h4"/><circle cx="12" cy="12" r="1.5"/>',
    black: '<rect x="3" y="4" width="18" height="12.5" rx="1.5"/><path d="M8.5 20h7M12 16.5V20"/><path d="M6 7l12 7"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    x: '<path d="M6 6l12 12M18 6L6 18"/>',
    alert: '<path d="M12 4l9 15.5H3z"/><path d="M12 10v4M12 17v.01"/>',
    sliders: '<path d="M6 4v6M6 14v6M12 4v2M12 10v10M18 4v10M18 18v2"/><path d="M4 12h4M10 8h4M16 16h4"/>',
    refresh: '<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3L19.5 9"/><path d="M19.5 4.5V9H15"/>',
    hourglass: '<path d="M7 3.5h10M7 20.5h10M8 3.5v3l4 5.5 4-5.5v-3M8 20.5v-3l4-5.5 4 5.5v3"/>',
    bolt: '<path d="M13 3L5 13.5h6l-1 7.5 8-10.5h-6z"/>',
    dot: '<circle cx="12" cy="12" r="4"/>',
  };
  const FILLED = new Set(['start', 'dot']); // solid shapes read better small
  const NS = 'http://www.w3.org/2000/svg';
  function html(name, size = 16) {
    const p = P[name] || P.dot;
    return `<svg class="ic ic-${name}" width="${size}" height="${size}" viewBox="0 0 24 24" fill="${FILLED.has(name) ? 'currentColor' : 'none'}" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${p}</svg>`;
  }
  function Icon(name, size = 16, doc = document) {
    const t = doc.createElement('template'); t.innerHTML = html(name, size);
    return doc.importNode(t.content.firstChild, true);
  }
  // icon + text in one inline span (for buttons and labels)
  Icon.label = (name, text, size = 15, doc = document) => {
    const s = doc.createElement('span'); s.className = 'icl';
    s.append(Icon(name, size, doc)); if (text) { const t = doc.createElement('span'); t.textContent = text; s.append(t); }
    return s;
  };
  Icon.html = html;
  Icon.names = Object.keys(P);
  // Static markup: <i data-ic="name"></i> placeholders become icons.
  Icon.hydrate = (root = document) => root.querySelectorAll('i[data-ic]').forEach(i => i.replaceWith(Icon(i.dataset.ic, +(i.dataset.size || 15), root.ownerDocument || root)));
  window.Icon = Icon;
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', () => Icon.hydrate()); else Icon.hydrate();
})();
