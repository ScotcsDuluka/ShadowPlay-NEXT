/* Read-only Core Modules. Names/descriptions are bundled fallback; status is local.
 * A server module catalog requires a real read-only API; never fake one.
 * Only the suite-level ShadowPlay power control remains.
 * CEF 73 compatible (ES5).
 */
(function (window, document) {
  'use strict';
  var $ = function (id) { return document.getElementById(id); };
  var tabs = ['Power','Core','Addons'];
  var moduleKeys = ['Container','Overlay','NodeApi','Capture','Graphics','Helper',
                    'Adapter','Hook','Ansel','Ffmpeg','Config'];
  var lastState = window.__quickState || null;
  var busy = false, busyTimer = null;
  function tr(key) {
    return window.LauncherI18n ? window.LauncherI18n.t(key) : key;
  }
  function setMessage(id, key) {
    var node = $(id);
    if (!node) return;
    node.setAttribute('data-i18n', key);
    node.textContent = tr(key);
  }
  var TAB_STORAGE_KEY = 'nv-quick-tab-v1';
  function readStoredTab() {
    try {
      var saved = window.localStorage.getItem(TAB_STORAGE_KEY);
      for (var i = 0; i < tabs.length; i++) if (tabs[i] === saved) return saved;
    } catch (e) {}
    return null;
  }
  function storeTab(tab) {
    try { window.localStorage.setItem(TAB_STORAGE_KEY, tab); } catch (e) {}
  }
  function show(tab) {
    for (var i = 0; i < tabs.length; i++) {
      var name = tabs[i], active = name === tab;
      var page = $('quickPage' + name), button = $('quickNav' + name);
      if (page) page.classList.toggle('active', active);
      if (button) {
        button.classList.toggle('active', active);
        if (active) button.setAttribute('aria-current', 'page');
        else button.removeAttribute('aria-current');
      }
    }
    if ($('quickMain')) $('quickMain').scrollTop = 0;
    storeTab(tab);
  }
  for (var t = 0; t < tabs.length; t++) {
    (function (name) {
      var button = $('quickNav' + name);
      if (button) button.addEventListener('click', function () { show(name); });
    })(tabs[t]);
  }
  // Digits 1..N switch quick pages; typing contexts are left alone.
  if (typeof document.addEventListener === 'function') {
    document.addEventListener('keydown', function (event) {
      if (!event || event.ctrlKey || event.altKey || event.metaKey) return;
      var key = event.key;
      if (!key || key.length !== 1 || key < '1' || key > String(tabs.length)) return;
      var target = event.target;
      var tag = target && target.tagName ? target.tagName.toLowerCase() : '';
      if (tag === 'input' || tag === 'select' || tag === 'textarea' || target.isContentEditable) return;
      show(tabs[Number(key) - 1]);
    });
  }
  show(readStoredTab() || 'Power');
  // The desktop Launcher provides local process/file telemetry; do not
  // represent it as authoritative server-owned catalog/version metadata.
  function moduleState(info) {
    if (!info || typeof info.installed !== 'boolean')
      return {key:'moduleWaiting',cls:'unknown'};
    if (!info.installed) return {key:'moduleMissing',cls:'missing'};
    if (info.processTracking === false) return {key:'moduleInstalled',cls:'installed'};
    if (info.processTracking === true && typeof info.running === 'boolean')
      return info.running ? {key:'running',cls:'running'}
                          : {key:'stopped',cls:'stopped'};
    return {key:'moduleInstalled',cls:'installed'};
  }
  function paintModules(mods) {
    for (var i = 0; i < moduleKeys.length; i++) {
      var id = moduleKeys[i], node = $('quickStatus' + id);
      if (!node) continue;
      var status = moduleState(mods && mods[id]);
      node.className = 'quick-module-state ' + status.cls;
      node.textContent = tr(status.key);
      node.setAttribute('data-i18n', status.key);
    }
  }
  function paint(state) {
    if (!state) return;
    lastState = state;
    paintModules(state.modules);
    var enabled = state.overlayEnabled === true;
    var known = typeof state.overlayEnabled === 'boolean';
    var toggle = $('quickPowerToggle');
    var card = document.querySelector && document.querySelector('.quick-power-card');
    if (card) {
      card.classList.toggle('on', known && enabled);
      card.classList.toggle('connecting', !known);
    }
    setMessage('quickPowerState', known ? (enabled ? 'quickIsOn' : 'quickIsOff') : 'connecting');
    setMessage('quickPowerNote', known ? 'quickPowerExplain' : 'quickRuntimeUnknown');
    if (toggle) {
      toggle.disabled = !known || busy || typeof window.cefQuery !== 'function' ||
        !window.LauncherCommands || typeof window.LauncherCommands.setOverlayEnabled !== 'function';
      toggle.setAttribute('aria-pressed', enabled ? 'true' : 'false');
      toggle.setAttribute('data-i18n', enabled ? 'quickPowerOff' : 'quickPowerOn');
      toggle.textContent = tr(enabled ? 'quickPowerOff' : 'quickPowerOn');
    }
    var runtime = state.overlayApi || {};
    var key = runtime.running && runtime.ready ? 'quickServiceReady'
      : runtime.running ? 'quickServiceWaiting' : 'quickServiceStopped';
    setMessage('quickEngineStatus', key);
  }
  window.onQuickLauncherState = paint;
  if (lastState) paint(lastState);
  else paintModules(null);
  var power = $('quickPowerToggle');
  if (power) power.addEventListener('click', function () {
    if (busy || !lastState || typeof lastState.overlayEnabled !== 'boolean') return;
    var commands = window.LauncherCommands;
    if (!commands || typeof commands.setOverlayEnabled !== 'function') return;
    busy = true;
    power.disabled = true;
    commands.setOverlayEnabled(!lastState.overlayEnabled);
    if (busyTimer) clearTimeout(busyTimer);
    busyTimer = setTimeout(function () {
      busy = false;
      paint(window.__quickState || lastState);
    }, 1400);
  });
  var openOverlay = $('quickOpenOverlay');
  if (openOverlay) openOverlay.addEventListener('click', function () {
    var commands = window.LauncherCommands;
    if (!commands || typeof commands.openOverlay !== 'function') return;
    var request = commands.openOverlay();
    // The shared command already reports errors; avoid unhandled UI rejections.
    if (request && typeof request.catch === 'function')
      request.catch(function () {});
  });
  var oldLanguageHook = window.onLauncherLanguageChanged;
  window.onLauncherLanguageChanged = function () {
    if (typeof oldLanguageHook === 'function') oldLanguageHook();
    if (lastState) paint(lastState);
  };
})(window, document);
