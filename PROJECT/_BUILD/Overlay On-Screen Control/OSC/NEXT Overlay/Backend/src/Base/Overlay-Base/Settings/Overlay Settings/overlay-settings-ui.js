/* NEXT Overlay - Overlay FPS preference page using the existing OSC settings shell. */
(function (window, document) {
    'use strict';

    var VERSION = 4;
    var state = window.__NEXT_OVERLAY_SETTINGS_UI__;
    if (state && state.version >= VERSION) return;
    window.__NEXT_OVERLAY_SETTINGS_UI__ = {version: VERSION, mounted: false};

    var CSS_HREF = '/next-overlay/www/assets/overlay-settings.css';
    var MIN_FPS = 60;
    var MAX_FPS = 240;
    var DEFAULT_FPS = 120;

    var navEntry = null;
    var page = null;
    var settingsRoot = null;
    var sidebar = null;
    var appBarTitle = null;
    var originalTitle = '';
    var originalVisibility = '';
    var originalPointerEvents = '';
    var backButton = null;
    var backHandler = null;
    var observer = null;

    function ensureStyles() {
        if (document.querySelector('link[data-next-overlay-settings-css]')) return;
        var link = document.createElement('link');
        link.rel = 'stylesheet';
        link.href = CSS_HREF;
        link.setAttribute('data-next-overlay-settings-css', 'true');
        document.head.appendChild(link);
    }

    function findNativeTitle(row) {
        var titleArea = row.querySelector('.nv-url-titles');
        if (!titleArea) return false;
        titleArea.innerHTML = '<div class="font-body1 font-color-primary">Overlay FPS render</div>';
        return true;
    }

    function createNavigationEntry() {
        var root = document.querySelector('igo-settings');
        if (!root || root.querySelector('[data-next-overlay-settings-entry]')) return;

        var host = root.firstElementChild || root;
        var source = root.querySelector('nv-item-button');
        if (!source) return;

        var row = source.cloneNode(true);
        if (!findNativeTitle(row)) return;

        var nativeIcon = row.querySelector('.nv-item-icon mat-icon');
        if (nativeIcon) {
            nativeIcon.removeAttribute('svgicon');
            nativeIcon.classList.add('material-icons');
            nativeIcon.textContent = 'speed';
        }

        row.setAttribute('data-next-overlay-settings-entry', 'true');
        row.setAttribute('role', 'button');
        row.setAttribute('aria-label', 'Overlay FPS render');
        row.setAttribute('tabindex', '0');
        row.addEventListener('click', function (event) {
            event.preventDefault();
            event.stopPropagation();
            openSettings();
        });
        row.addEventListener('keydown', function (event) {
            if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault();
                event.stopPropagation();
                openSettings();
            }
        });

        host.appendChild(row);
        navEntry = row;
        settingsRoot = root;
        window.__NEXT_OVERLAY_SETTINGS_UI__.mounted = true;
    }

    function setFps(value, range, output) {
        var parsed = Number(value);
        if (!Number.isFinite(parsed)) return;
        var fps = Math.max(MIN_FPS, Math.min(MAX_FPS, Math.round(parsed)));
        range.value = String(fps);
        range.style.setProperty('--next-overlay-slider-progress',
            ((fps - MIN_FPS) / (MAX_FPS - MIN_FPS) * 100) + '%');
        output.textContent = fps + ' FPS';
        output.setAttribute('aria-label', fps + ' frames per second');
    }

    function parseHostFps(text) {
        var snapshot;
        try {
            snapshot = JSON.parse(text);
        } catch (error) {
            throw new Error('HOST128 returned invalid FPS JSON');
        }
        if (!snapshot || snapshot.error ||
            !Number.isInteger(snapshot.fps) || snapshot.fps < 15 || snapshot.fps > 240) {
            throw new Error(snapshot && snapshot.error
                ? String(snapshot.error)
                : 'HOST128 returned an invalid FPS value');
        }
        return {fps: snapshot.fps};
    }

    function requestHostFps(command, fps, onSuccess, onFailure) {
        if (typeof window.cefQuery !== 'function') {
            onFailure(-1, 'Native CEF query is not available');
            return;
        }
        var request = {command: command};
        if (command === 'QUERY_OSC_SET_FPS') request.fps = fps;
        window.cefQuery({
            request: JSON.stringify(request),
            onSuccess: onSuccess,
            onFailure: onFailure
        });
    }

    function restoreAppBar() {
        if (appBarTitle) appBarTitle.textContent = originalTitle;
        if (backButton && backHandler) {
            backButton.removeEventListener('click', backHandler, true);
        }
        if (settingsRoot) {
            settingsRoot.style.visibility = originalVisibility;
            settingsRoot.style.pointerEvents = originalPointerEvents;
        }
        backButton = null;
        backHandler = null;
        appBarTitle = null;
    }

    function closeSettings() {
        if (!page) return;
        if (page.parentNode) page.parentNode.removeChild(page);
        page = null;
        restoreAppBar();
        if (navEntry && navEntry.isConnected) navEntry.focus();
    }

    function openSettings() {
        if (page && page.isConnected) return;

        sidebar = document.querySelector('nv-sidebar');
        settingsRoot = document.querySelector('igo-settings');
        if (!sidebar || !settingsRoot) return;

        var appBar = sidebar.querySelector('nv-app-bar');
        appBarTitle = appBar && appBar.querySelector('.title');
        if (appBarTitle) {
            originalTitle = appBarTitle.textContent;
            appBarTitle.textContent = 'Overlay Settings';
        }

        backButton = appBar && appBar.querySelector('button');
        if (backButton) {
            backHandler = function (event) {
                event.preventDefault();
                event.stopPropagation();
                event.stopImmediatePropagation();
                closeSettings();
            };
            backButton.addEventListener('click', backHandler, true);
        }

        originalVisibility = settingsRoot.style.visibility;
        originalPointerEvents = settingsRoot.style.pointerEvents;
        settingsRoot.style.visibility = 'hidden';
        settingsRoot.style.pointerEvents = 'none';

        page = document.createElement('section');
        page.className = 'next-overlay-settings-page settings-system nv-hig';
        page.setAttribute('role', 'region');
        page.setAttribute('aria-label', 'Overlay Settings');
        page.innerHTML =
            '<div class="next-overlay-settings-content">' +
                '<div class="next-overlay-settings-section nv-label">Rendering</div>' +
                '<div class="next-overlay-settings-row">' +
                    '<div class="next-overlay-settings-heading font-body1 font-color-primary">Overlay FPS render</div>' +
                    '<div class="next-overlay-settings-description font-body2 font-color-tertiary">Set the desktop overlay frame-rate limit.</div>' +
                    '<div class="next-overlay-settings-value font-body1 font-color-primary" data-role="value">120 FPS</div>' +
                    '<input class="next-overlay-settings-slider" data-role="range" type="range" min="60" max="240" step="1" value="120" aria-label="Overlay FPS render" disabled>' +
                    '<div class="next-overlay-settings-ticks font-body3 font-color-tertiary" aria-hidden="true">' +
                        '<span>60</span><span>120</span><span>180</span><span>240</span>' +
                    '</div>' +
                    '<div class="next-overlay-settings-status font-body2 font-color-tertiary" data-role="status" role="status" aria-live="polite">Reading HOST128 FPS setting…</div>' +
                    '<button class="next-overlay-settings-retry" data-role="retry" type="button" hidden>Retry</button>' +
                '</div>' +
            '</div>';

        sidebar.appendChild(page);

        var currentPage = page;
        var range = page.querySelector('[data-role="range"]');
        var output = page.querySelector('[data-role="value"]');
        var status = page.querySelector('[data-role="status"]');
        var retry = page.querySelector('[data-role="retry"]');
        var persistedFps = DEFAULT_FPS;
        var saving = false;
        var loading = false;

        function setStatus(message, isError) {
            if (!currentPage.isConnected) return;
            status.textContent = message;
            status.setAttribute('data-state', isError ? 'error' : 'normal');
        }

        function applyHostState(text, message) {
            var snapshot = parseHostFps(text);
            persistedFps = snapshot.fps;
            setFps(Math.max(MIN_FPS, Math.min(MAX_FPS, persistedFps)), range, output);
            if (persistedFps < MIN_FPS) {
                output.textContent = persistedFps + ' FPS';
                setStatus('The saved Host limit is below 60 FPS. Move the slider to set a value from 60–240.', true);
            } else {
                setStatus(message || 'Loaded from NEXT OSC128.', false);
            }
            range.disabled = false;
            retry.hidden = true;
        }

        function loadHostFps() {
            if (!currentPage.isConnected || loading || saving) return;
            loading = true;
            range.disabled = true;
            retry.hidden = true;
            setStatus('Reading HOST128 FPS setting…', false);
            requestHostFps('QUERY_OSC_GET_FPS', null, function (text) {
                loading = false;
                if (!currentPage.isConnected) return;
                try {
                    applyHostState(text, 'Loaded from NEXT OSC128.');
                } catch (error) {
                    range.disabled = true;
                    retry.hidden = false;
                    setStatus(error.message, true);
                }
            }, function (code, error) {
                loading = false;
                if (!currentPage.isConnected) return;
                range.disabled = true;
                retry.hidden = false;
                setStatus('Could not read HOST128 FPS (' + code + '): ' + error, true);
            });
        }

        function saveFps() {
            if (!currentPage.isConnected || saving || loading) return;
            var requestedFps = Math.max(MIN_FPS, Math.min(MAX_FPS, Math.round(Number(range.value))));
            if (!Number.isFinite(requestedFps) || requestedFps === persistedFps) {
                setFps(Math.max(MIN_FPS, persistedFps), range, output);
                return;
            }

            saving = true;
            range.disabled = true;
            retry.hidden = true;
            setStatus('Applying and saving…', false);
            requestHostFps('QUERY_OSC_SET_FPS', requestedFps, function (text) {
                saving = false;
                if (!currentPage.isConnected) return;
                try {
                    var saved = parseHostFps(text);
                    if (saved.fps !== requestedFps)
                        throw new Error('HOST128 did not confirm the requested FPS value');
                    applyHostState(text, 'Applied and saved by NEXT OSC128.');
                } catch (error) {
                    setFps(Math.max(MIN_FPS, Math.min(MAX_FPS, persistedFps)), range, output);
                    range.disabled = true;
                    retry.hidden = false;
                    setStatus('Host did not confirm the save: ' + error.message, true);
                }
            }, function (code, error) {
                saving = false;
                if (!currentPage.isConnected) return;
                setFps(Math.max(MIN_FPS, Math.min(MAX_FPS, persistedFps)), range, output);
                range.disabled = false;
                setStatus('Host save failed (' + code + '): ' + error, true);
            });
        }

        range.addEventListener('input', function () {
            setFps(range.value, range, output);
        });
        range.addEventListener('change', saveFps);
        retry.addEventListener('click', loadHostFps);
        loadHostFps();
        range.focus();
    }

    function handleKeydown(event) {
        if (event.key === 'Escape' && page && page.isConnected) {
            event.preventDefault();
            event.stopPropagation();
            closeSettings();
        }
    }

    function observeApp() {
        ensureStyles();
        createNavigationEntry();

        if (observer) observer.disconnect();
        observer = new MutationObserver(function () {
            ensureStyles();
            createNavigationEntry();
            if (page && !document.contains(page)) {
                page = null;
                restoreAppBar();
            }
        });
        observer.observe(document.documentElement, {childList: true, subtree: true});
        document.addEventListener('keydown', handleKeydown, true);
    }

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', observeApp, {once: true});
    } else {
        observeApp();
    }
})(window, document);
