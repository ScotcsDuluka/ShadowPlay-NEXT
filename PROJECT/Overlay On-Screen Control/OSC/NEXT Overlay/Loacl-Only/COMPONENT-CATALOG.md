# NEXT Overlay — Component Catalog

> Generated from the compiled UI bundles in NEXT Overlay/Frontend/osc. This is a static metadata inventory, not recovered Angular source code. No bundle or application source file is modified by this generator.

- Generated: 2026-12-23T14:44:45.219Z
- Selector metadata blocks scanned: **258**
- Element/component selector definitions extracted: **186**
- Attribute-only / non-element selector blocks omitted: **72**
- Unique element selectors: **172**
- Product-specific selector families (nv- / igo- / gfn- / app-): **129**
- Input/output names are taken from Angular component metadata where present. Missing values mean the compiled metadata did not expose that property in the scanned shape; they do not prove that a component has no internal state or events.

## Bundle provenance

| Bundle | Bytes | SHA-256 | Selector metadata | Element selectors | External JS source map |
|---|---:|---|---:|---:|---|
| 137.b12ae6cf932a6e38.js | 64,130 | 887493acfe5fc6c93634bf1a16accf8ded5cdf1ae97122360d67dcf233517c17 | 3 | 3 | Not found |
| 177.51c6c837ebd192b5.js | 32,485 | 129dd911caee0211bd431c1654e229c7227edc799110fcfc3cde7c72322e3cbc | 1 | 1 | Not found |
| 832.bd2a3a59d362eb64.js | 24,880 | 80ca9664a59174326e910268d50476d649374e0fba438e2fc02f01fffd1b8fb5 | 1 | 1 | Not found |
| main.497d57969ef1c036.js | 7,638,924 | 45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c | 253 | 181 | Not found |

## Selector families

| Family | Unique names |
|---|---:|
| Angular CDK | 4 |
| Angular framework | 3 |
| Angular Material | 28 |
| Application shell | 6 |
| GeForce NOW | 32 |
| In-Game Overlay | 34 |
| Libraries / utilities | 3 |
| Native HTML / other | 5 |
| NVIDIA native | 57 |

## Product-specific components

The following sections list the application-owned selector families. Each row is one unique selector. Repeated metadata definitions are included in the occurrence count.

### NVIDIA native

| Selector | Inputs | Outputs | Metadata | Bundle occurrences |
|---|---|---|---|---:|
| `nv-accordion` | `list` | `changed` | — | 1 |
| `nv-ai-chatbox` | — | — | view query | 1 |
| `nv-app-bar` | — | — | view query | 1 |
| `nv-browser-item` | `item`, `activeItem`, `noChevron` | — | — | 1 |
| `nv-center-pane` | — | — | — | 1 |
| `nv-client-area` | — | — | view query | 1 |
| `nv-divider` | `marginNotReq` | — | — | 1 |
| `nv-dropdown` | `maxHeight`, `disabled`, `input`, `textFont16`, `isBackgroundColorReq`, `dividerIndex`, `selection` | `selectionChanged` | view query | 1 |
| `nv-folder-browser` | `title`, `source`, `placeholder`, `caller`, `disabled`, `external`, `showTitle`, `openFunction`, `files`, `pathLocation` | `clicked`, `selected` | view query | 1 |
| `nv-g-assist` | `interactive`, `minimized` | `onClosed`, `onDragOrResizeEnded`, `onResizeStarted` | view query | 1 |
| `nv-gallery-item` | `item`, `scrolling`, `activeItem`, `thumbSize`, `initialDelay` | — | — | 1 |
| `nv-hig-alert-dialog` | `value`, `dialogData` | — | — | 1 |
| `nv-hig-bottom-sheet` | `data` | `primaryButtonClick`, `secondaryButtonClick`, `linkClick` | standalone | 1 |
| `nv-hig-carousel` | — | — | view query | 1 |
| `nv-hig-cell-comparison` | `data` | — | standalone | 1 |
| `nv-hig-dialog` | `data` | `primaryButtonClick`, `secondaryButtonClick`, `radioButtonClick`, `linkClick` | standalone | 1 |
| `nv-hig-fullpage-dialog` | `data` | `buttonClick` | standalone; view query | 1 |
| `nv-hig-list-insert` | `data` | `primaryButtonClicked`, `secondaryButtonClicked`, `iconButtonClicked` | standalone | 1 |
| `nv-hig-list-item` | `cardData`, `dialogPanelClass`, `useDifferForUpdate` | `primaryButtonClicked`, `secondaryButtonClicked`, `toggleClicked`, `selectionChanged`, `primaryContextButtonClicked`, `secondaryContextButtonClicked` | standalone | 1 |
| `nv-hig-list-item-context` | `cardData` | — | standalone | 1 |
| `nv-hig-list-item-context-cta` | `cardData` | `primaryButtonClicked`, `secondaryButtonClicked` | standalone | 1 |
| `nv-hig-list-item-core` | `cardData` | — | standalone | 1 |
| `nv-hig-list-item-lead` | `cardData` | `checkboxClicked` | standalone | 1 |
| `nv-hig-list-item-trail` | `cardData`, `spinnerDiameter`, `dialogPanelClass`, `useDifferForListItemUpdate` | `primaryButtonClicked`, `secondaryButtonClicked`, `toggleClicked`, `selectionChanged` | standalone | 1 |
| `nv-hig-marquee` | `tileData`, `useMarqueeScrim`, `phoneMarqueeEnabled`, `mobileMode`, `tvMode`, `dismissRatio`, `enablePaginatorNavigation`, `gradientOverrides`, `overlayOverrides`, `enableAnimation`, `enableContentVisibilityOptimization`, `imageOverrides` | `actionClicked`, `viewAppDetails`, `imageLoadFailure`, `marqueeScrolled`, `paginatorRepositioned`, `initialized`, `beforeChangeSlide`, `marqueeAutoScrollCancelled` | standalone; view query | 1 |
| `nv-hig-progress-circular` | `isTv`, `mode`, `value`, `diameter` | — | standalone | 1 |
| `nv-hig-resource-progress-bar` | `resourceType`, `isWarningState`, `resourceRemainingCardData`, `resourceTotalCardData`, `warningMessageData`, `progressValue`, `isFullResourceState` | — | standalone | 1 |
| `nv-hig-rotary` | `input`, `disabled`, `initialState`, `continuous` | `selectionChanged` | standalone; view query | 1 |
| `nv-hig-sidebar` | `expandable`, `showBorder`, `enlargeFocusedItem`, `gradientOnFocusedItem`, `showBorderOnSelectedItem`, `hideAccountItemWhenCollapsed`, `expand`, `currentSelectedItem`, `accountInfoSidebarItem`, `pageNavSidebarItems`, `modalNavSidebarItems` | `itemClicked` | standalone; view query | 1 |
| `nv-hig-slider` | `min`, `max`, `step`, `default`, `disabled`, `thumbLabel`, `animating`, `tickInterval`, `value`, `valueEntry`, `formatTextAs` | `valueChange`, `change`, `input` | standalone; host bindings; view query | 1 |
| `nv-hig-table-comparison` | `columns` | `columnActionClick` | standalone | 1 |
| `nv-hig-three-quarter-sheet` | `data` | `primaryButtonClick`, `secondaryButtonClick`, `radioButtonClick`, `augmentedButtonClick`, `linkClick` | standalone | 1 |
| `nv-igo` | — | — | host bindings; view query | 1 |
| `nv-information-dialog` | — | — | standalone; view query | 1 |
| `nv-input` | `textMaxLength`, `text`, `disabled`, `characterCounter`, `readonly`, `tabindex`, `placeholderText`, `isColorCode`, `defaultColorCode` | `textChange`, `stringChange`, `focus`, `blur` | — | 1 |
| `nv-item-button` | `svgIcon`, `urlIcon`, `iconOnRight`, `disabled`, `focusEnabled`, `titleString`, `titleArg`, `tooltip`, `subTitle`, `subTitleArg`, `chevron`, `subtitleVisible`, `secondButton`, `mainMenuUse`, `subText`, `titleFontBold`, `rotaryButtonSub`, `tvRightIconExtraPadding`, `tabindex`, `alignEnlargeFont`, `applyGeometry` | `clicked`, `secondButtonclicked` | view query | 1 |
| `nv-keyboard` | — | — | standalone; host bindings; view query | 1 |
| `nv-keyboard-hint` | — | — | standalone | 1 |
| `nv-main-menu-item` | `icon`, `titleString`, `subTitle`, `subTitleArg`, `disabled`, `subtitleVisible`, `sidePaddingRotary`, `iconExtraPaddingTop` | — | — | 1 |
| `nv-microphone-status` | — | `changed` | view query | 1 |
| `nv-network-status` | — | `changed` | view query | 1 |
| `nv-osc-notifier` | — | — | — | 1 |
| `nv-osd` | — | — | view query | 1 |
| `nv-performance-overlay` | — | `created` | view query | 1 |
| `nv-preview-meme` | — | — | view query | 1 |
| `nv-radio-button` | `selection`, `input`, `disabled` | `changedSelection` | — | 1 |
| `nv-ranged-slider` | `leftPosition`, `rightPosition`, `value`, `step`, `disabled`, `disableTrim` | `leftPositionChange`, `rightPositionChange`, `valueChange` | — | 1 |
| `nv-recent-view` | — | — | view query | 1 |
| `nv-rotary` | `input`, `subTitle`, `subTitleArg`, `disabled`, `width`, `title`, `initialState`, `continuous`, `svgIcon` | `selectionChanged` | view query | 1 |
| `nv-shadowplay-status` | `mode` | `changed` | view query | 1 |
| `nv-shortcut` | `shortcutName`, `shortcutNameParams`, `dimmed`, `shortcutString`, `deviceOS` | `shortcutData` | view query | 1 |
| `nv-sidebar` | — | — | view query | 1 |
| `nv-slider` | `min`, `max`, `value`, `step`, `defaultValue`, `rangeMin`, `rangeMax`, `ticks`, `activeTrackHidden`, `onlyThumbs`, `snapToDefault`, `skipSnapWhenKbInput`, `setWidthOnMin`, `noTickText`, `colorLeftActive`, `disabled` | `valueChange` | host bindings; view query | 1 |
| `nv-statistics-overlay` | — | `changed` | view query | 1 |
| `nv-survey` | `nvSize`, `nvContainerSize`, `nvErrorSize`, `nvSource`, `failSilently`, `isSurveyError` | `continue`, `nvOnClose`, `nvOnSend` | standalone; host bindings; view query | 1 |
| `nv-virtual-grid-container` | — | — | host bindings; view query | 1 |
| `nv-virtual-grid-item` | `itemWidth`, `itemHeight`, `multiSelectAvailable`, `multiSelectModeOn`, `useOutline`, `selectedItemIndex`, `showFocusAlways`, `item` | — | — | 1 |

### In-Game Overlay

| Selector | Inputs | Outputs | Metadata | Bundle occurrences |
|---|---|---|---|---:|
| `igo-audio` | — | — | — | 1 |
| `igo-browser` | — | — | — | 1 |
| `igo-debug` | — | — | — | 1 |
| `igo-filter-editbox` | `control`, `filter` | — | — | 1 |
| `igo-filter-slider` | `control`, `filter`, `disabled` | — | — | 1 |
| `igo-g-assist-chart-dialog` | — | — | standalone | 1 |
| `igo-g-assist-chart-element` | `onLoad`, `expanded`, `rawData`, `chartData`, `chartOptions` | — | standalone | 1 |
| `igo-g-assist-chat-input-box` | `chatInputCallback`, `chatHistory`, `asrHotkey`, `disabled`, `capturingASR`, `waitingOnASR`, `isASRReady`, `isInteractive` | — | view query | 1 |
| `igo-g-assist-chat-input-message` | `inputQuery`, `isInteractive` | — | — | 1 |
| `igo-g-assist-chat-output-message` | `onLoad`, `responseStr`, `chartData`, `chartOptions`, `imageData`, `isLoading`, `messageData`, `messageHtml`, `isInteractive` | — | — | 1 |
| `igo-g-assist-image-dialog` | — | — | standalone | 1 |
| `igo-g-assist-image-element` | `image`, `onLoad`, `expanded` | — | — | 1 |
| `igo-gallery` | — | — | view query | 1 |
| `igo-gamepad-control-hint` | `hint`, `svgIcon` | — | — | 1 |
| `igo-gameplay` | `bitRate` | `bitRateChange` | — | 1 |
| `igo-gassist-settings-menu` | — | — | — | 1 |
| `igo-general` | — | — | — | 1 |
| `igo-highlights` | — | — | — | 1 |
| `igo-hud` | — | — | — | 1 |
| `igo-input-control` | — | — | view query | 1 |
| `igo-interactive-persistent-overlay` | — | — | host bindings | 1 |
| `igo-ngx` | — | — | — | 1 |
| `igo-notifications` | — | — | — | 1 |
| `igo-nv-grid` | — | — | — | 1 |
| `igo-performance` | — | — | — | 1 |
| `igo-performance-metrics-menu` | — | — | — | 1 |
| `igo-preview` | — | — | view query | 1 |
| `igo-reflex-analyzer` | — | — | — | 1 |
| `igo-settings` | — | — | — | 1 |
| `igo-settings-base` | — | — | — | 1 |
| `igo-shortcuts` | — | — | — | 1 |
| `igo-storage` | — | — | — | 1 |
| `igo-system` | — | — | — | 1 |
| `igo-video` | — | — | — | 1 |

### GeForce NOW

| Selector | Inputs | Outputs | Metadata | Bundle occurrences |
|---|---|---|---|---:|
| `gfn-content-rating` | `contentRatings` | — | — | 1 |
| `gfn-ecom-dialog` | — | — | — | 1 |
| `gfn-join-now` | `data` | `primaryButtonClicked`, `closeButtonClicked`, `loginButtonClicked` | — | 1 |
| `gfn-login-bridge-state` | — | — | — | 1 |
| `gfn-membership-not-updated` | `data` | `closeButtonClicked` | — | 1 |
| `gfn-membership-refresh-error` | `data` | `closeButtonClicked` | — | 1 |
| `gfn-membership-update-progress` | `data` | `primaryButtonClicked`, `closeButtonClicked` | — | 1 |
| `gfn-network-completed` | `nvTestData`, `isHandset` | — | — | 1 |
| `gfn-network-dialog-state` | — | `buttonClicked` | — | 1 |
| `gfn-network-icons` | `progressState`, `nvTestData`, `maxDisplayState`, `isWebRtcNetworkTest` | — | — | 1 |
| `gfn-network-test` | `nvClientApp`, `networkTestResult`, `cmsId` | — | — | 1 |
| `gfn-network-test-analyzer` | `data` | — | — | 1 |
| `gfn-network-test-dialog` | — | — | — | 1 |
| `gfn-network-test-error` | `networkTestErrorText`, `zoneName`, `showFirewallHelpLink`, `firewallHelpUrl`, `firewallHelpShortUrl`, `firewallLinkText`, `nvClient` | `tryAgain`, `close`, `continue` | — | 1 |
| `gfn-network-test-warning` | `warningInfo` | — | — | 1 |
| `gfn-network-tips` | `networkConditionsData` | — | — | 1 |
| `gfn-nw-test-button-placer` | `placementCriteria` | `tryAgain`, `close`, `continue` | — | 1 |
| `gfn-oobe` | — | `agreeButtonClicked` | — | 1 |
| `gfn-oobe-welcome` | `tvMode` | `agreeButtonClick` | host bindings; view query | 1 |
| `gfn-playtestlive-error` | `primaryButton` | `primaryButtonClick` | — | 1 |
| `gfn-playtestlive-feedbackhig` | `primaryButton` | `primaryButtonClick` | — | 1 |
| `gfn-playtestlive-microphonepreview` | `primaryButton` | `primaryButtonClick` | view query | 1 |
| `gfn-playtestlive-permissionhig` | `primaryButton` | `primaryButtonClick`, `secondaryButtonClick` | — | 1 |
| `gfn-playtestlive-webcampreview` | — | `secondaryButtonClick` | view query | 1 |
| `gfn-playtime-not-updated` | `data` | `closeButtonClicked` | — | 1 |
| `gfn-playtime-update-progress` | `data` | `primaryButtonClicked`, `closeButtonClicked` | — | 1 |
| `gfn-pwa-setup-guidance` | — | — | — | 1 |
| `gfn-server-status-link` | — | — | standalone | 1 |
| `gfn-small-landscape-loader` | `loadingScreensData`, `showVideo`, `showHeaderSection`, `canShowRating`, `showSessionCleanupDesc`, `contentRatings`, `showUpsellCta`, `canHardUpsell` | `clickUpgradeButton`, `clickViewAccountButton` | — | 1 |
| `gfn-uds-graph` | `min`, `max`, `score`, `label`, `level` | — | — | 1 |
| `gfn-uds-score-container` | `saScores` | — | — | 1 |
| `gfn-uds-ui` | `launchSource`, `response` | `udsUIClosed` | host bindings | 1 |

### Application shell

| Selector | Inputs | Outputs | Metadata | Bundle occurrences |
|---|---|---|---|---:|
| `app-filter-section` | `filterStack`, `currentSlotIndex`, `setUseCase` | — | view query | 1 |
| `app-game-filters` | — | — | — | 1 |
| `app-instant-replay` | — | — | — | 1 |
| `app-main-menu` | — | — | view query | 1 |
| `app-photo-mode` | — | — | — | 1 |
| `app-root` | — | — | — | 1 |

### Angular Material

- `mat-accordion`
- `mat-bottom-sheet-container`
- `mat-card`
- `mat-card-content`
- `mat-checkbox`
- `mat-dialog-container`
- `mat-divider`
- `mat-expansion-panel`
- `mat-expansion-panel-header`
- `mat-hint`
- `mat-icon`
- `mat-menu`
- `mat-option`
- `mat-panel-title`
- `mat-progress-bar`
- `mat-progress-spinner`
- `mat-pseudo-checkbox`
- `mat-radio-button`
- `mat-radio-group`
- `mat-select`
- `mat-slide-toggle`
- `mat-slider`
- `mat-snack-bar-container`
- `mat-tab`
- `mat-tab-body`
- `mat-tab-group`
- `mat-tab-header`
- `mat-tooltip-component`

### Angular CDK

- `cdk-accordion`
- `cdk-accordion-item`
- `cdk-dialog-container`
- `cdk-virtual-scroll-viewport`

### Angular framework

- `ng-component`
- `ng-template`
- `router-outlet`

### Libraries / utilities

- `lib-oauth-overlay`
- `qrcode`
- `simple-snack-bar`

### Native HTML / other

- `button`
- `canvas`
- `disabled`
- `form`
- `input`

## Interpretation and boundaries

- nv-* contains NVIDIA-owned UI primitives and feature components. Their compiled Inputs/Outputs are useful contracts, but their template, services, injection tokens and lifecycle remain compiled/minified implementation details.
- igo-* contains In-Game Overlay surfaces and settings modules. These are not interchangeable with gfn-* website components.
- gfn-* contains GeForce NOW web application surfaces. It is a separate product/UI domain from the in-game overlay.
- mat-* and cdk-* are Angular Material/CDK implementation primitives. Prefer consuming NVIDIA wrappers (nv-*) where their behavior is part of the intended design.
- Standard HTML selectors such as button, input, form and canvas may appear in Angular metadata for embedded templates; they are not custom reusable components by themselves.
- This inventory does not yet establish runtime behavior. Validate focus, keyboard/gamepad navigation, hover, pointer capture, dialog stacking, routing, CEF host commands and backend IPC separately before reusing a component.
- The bundle is a compiled artifact; absent .map files means original TypeScript/template source cannot be reconstructed exactly from this folder alone. Do not treat decompiled output as vendor source.
- NVIDIA bundle assets and implementations remain subject to their applicable license/redistribution restrictions. This catalog records names and public-facing metadata only; it does not copy templates or implementation bodies.
## Composition and interaction findings

### In-Game Overlay root and navigation shell

- nv-igo is the IGO root composition. Its compiled template mounts nv-osc-notifier, conditionally mounts igo-nv-grid, conditionally mounts the sidebar, mounts nv-osd, and conditionally mounts igo-input-control. Its host also handles keydown. The root host CSS uses absolute full-viewport geometry and pointer-events: none; interactive child surfaces must deliberately restore pointer handling.
- nv-sidebar owns nv-app-bar plus two router outlets: a sidebar content outlet and a named centerPane outlet. Its sidebar content includes nvSpatialNavigationContainer and captureFocusForChild. The host handles mousedown and route animations.
- nv-sidebar native geometry is 512px wide (690px in TV view), with pointer-events: auto and z-index 999. Treat this as shell geometry, not a global sizing rule for every screen.
- nv-center-pane is a router-outlet host. It is a route composition point, not a visual control.
- igo-settings is a navigation surface composed from nv-item-button entries (General, Gameplay, System, Keyboard Shortcuts, Notifications, Highlights, Audio, Video Capture, Storage and Debug).
- igo-notifications uses mat-slide-toggle with ngModelChange and a change handler, plus the NVIDIA notification-row structure. A custom replacement must preserve both model update and the change callback semantics.

### Reusable control contracts observed

- nv-item-button exposes title/icon/subtitle, disabled, tooltip, chevron, tabindex and geometry-related inputs. Its outputs are clicked and secondButtonclicked. It is a native NVIDIA navigation/action control; prefer reusing it over drawing a visually similar button.
- nv-input exposes text, textMaxLength, disabled, readonly, placeholderText and related inputs; it emits textChange, stringChange, focus and blur. Its compiled template uses matInput.
- nv-dropdown exposes selection and display/disabled inputs, emits selectionChanged, and is wired to matMenu plus CDK focus monitoring.
- nv-slider exposes value/range/step/tick/disabled behavior and emits valueChange. Its host binds focus, mouseenter, click and keydown; CSS-only recreation would omit keyboard and focus behavior.
- nv-hig-dialog and nv-hig-three-quarter-sheet expose action outputs for primary/secondary buttons, radio selection and links. nv-hig-dialog also includes focus-trap and spatial-navigation behavior in its compiled template.
- nv-hig-sidebar exposes navigation collections and emits itemClicked. It should be treated as a navigation system rather than a decorative panel.

### Theme and visual tokens

- index.html defines 343 unique CSS custom-property names; the compiled styles stylesheet defines 560. Many are Angular Material/MDC tokens; the application-specific families include primary, accent, warn, secondary, hig, nv, igo, sidebar and geometry.
- Key values in index.html: --accent-500: #76b900; --primary-800: #292929; --primary-900: #191919; --warn-500: #ffb43e.
- HIG/layout values include --hig-sidebar-bg: #191919; --hig-ui-text-primary-color: rgba(255,255,255,.9); --hig-ui-text-secondary-color: rgba(255,255,255,.7); --sidebar-content-bg-color: #191919.
- Overlay notification values include --osc-notifier-bg-color: rgba(0,0,0,.85) and --osc-notifier-text-color: rgba(255,255,255,.9).
- Geometry tokens are --geometry-border-radius-sm: 2px, --geometry-border-radius-md: 4px and --geometry-border-radius-lg: 8px.
- The page loads NVIDIA Sans regular/medium/bold font files and Material Icons. Preserve the font/icon mapping when evaluating visual differences.

### CEF and backend boundary

- NEXT Helper injects config.js, crimson-shim.js and Overlay-Base scripts before the vendor app bundle. The shim routes QUERY_IPC_EXTENSION_MESSAGE through the Helper HTTP bridge to NEXT Backend; other commands fall through to native cefQuery when available.
- Persistent IPC calls receive updates from the NEXT Backend event queue through the NEXT Helper /__crimson/events long-poll route. Do not replace persistent callbacks with one-shot HTTP responses.
- Page open/close intents are delivered through ShareServer.RegisterWindowStateChangeNotifications as overlayToggle/dismiss, with pending intent handling for late listener initialization.
- Frontend/osc is the vendor bundle and remains read-only during UI analysis. These extraction tools inspect compiled assets; they do not patch, rewrite or serve the bundle.

### Validation status

- Completed here: static bundle scan, metadata extraction, root/layout template inspection, CSS token inventory and node --check for the catalog generator.
- Not performed by this extractor: live CEF interaction, input/focus regression, gamepad navigation, Build staging or deployment.
