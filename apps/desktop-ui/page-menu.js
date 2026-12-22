// The browser's own right-click menu (Back, Reload, Save as, Print) never
// shows: StageBay draws its own (`src/ctx_menu.rs`). The two helpers below
// give that menu the clipboard; nothing leaves the computer.
(function () {
  'use strict';
  window.addEventListener('contextmenu', (e) => e.preventDefault());
  window.sbCopy = (text) => { navigator.clipboard.writeText(text).catch((e) => console.error('copy', e)); };
  // `what`: cut, copy, paste or all, on the text field `el`.
  window.sbEdit = async (el, what) => {
    const from = el.selectionStart, to = el.selectionEnd;
    const picked = from === null ? '' : el.value.slice(from, to);
    el.focus();
    if (from !== null) el.setSelectionRange(from, to);
    try {
      if (what === 'all') el.select();
      if (what === 'cut' || what === 'copy') await navigator.clipboard.writeText(picked);
      // execCommand keeps the field's undo and sends the input event the page listens to.
      if (what === 'cut') document.execCommand('delete');
      if (what === 'paste') document.execCommand('insertText', false, await navigator.clipboard.readText());
    } catch (e) { console.error(what, e); }
  };
})();
