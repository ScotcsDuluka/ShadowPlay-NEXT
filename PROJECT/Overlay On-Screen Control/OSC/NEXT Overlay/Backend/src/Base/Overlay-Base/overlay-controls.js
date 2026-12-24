/* NEXT Overlay web controls: initial page-open + in-page Alt+X shortcut. */
(function (global) {
    'use strict';
    if (global.__nextOverlayWebControls) return;
    var shim = global.__crimsonShim;
    if (!shim || typeof shim.pageAction !== 'function') return;
    global.__nextOverlayWebControls = true;

    global.addEventListener('keydown', function (event) {
        if (!event || event.defaultPrevented || event.repeat || event.isComposing) return;
        if (!event.altKey || event.ctrlKey || event.metaKey || String(event.key || '').toLowerCase() !== 'x') return;
        var target = event.target;
        if (target && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName || ''))) return;
        event.preventDefault();
        event.stopPropagation();
        shim.pageAction('toggle');
    }, true);

    // pageAction queues this until Angular registers its persistent window-state listener.
    global.setTimeout(function () { shim.pageAction('open'); }, 0);
})(window);