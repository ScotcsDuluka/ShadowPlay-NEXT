# Overlay Settings (native Angular child)

`native-overlay-settings-page.cjs` is the build-time owned page definition. The native manifest compiler loads it to register `settings/overlay-settings`, the main Settings item (native `nv-item-button` and chevron), and a dedicated native Angular child extending the vendor Settings base. Only the child renders the existing `nv-hig-slider` and invokes `QUERY_OSC_GET_FPS` / `QUERY_OSC_SET_FPS`; native Back and Escape navigate to `settings/settings`. The verified historical reference runtime/styles are carried forward without changing the original vendor file or adding a runtime Node dependency. DEV Playground continues to supply simulated FPS data through its existing IPC bridge.

`overlay-settings-ui.js` and `overlay-settings.css` are older DOM-injection reference assets. They are not injected in current Helper builds and are retained unchanged; do not restore their custom HTML slider. The page-specific module above is the source for the native route.

The child uses the original native Audio Settings host layout rule, which positions the component host absolutely so the vendor sidebar's existing level 1-to-2 slide/fade and RTL animation can move its left/right position. No custom transition or animation is introduced.

The confirmed historical 
ative-fps-reference.cjs is now kept alongside this page source. NativeUI imports it only during exact build-time composition; the reference bytes and SHA-256 are unchanged.
