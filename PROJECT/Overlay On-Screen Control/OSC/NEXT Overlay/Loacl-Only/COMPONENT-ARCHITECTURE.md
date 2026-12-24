# NEXT Overlay — Component Architecture

> Static analysis of compiled Angular component metadata. This report records public-facing component contracts, template composition signals, style hooks and event bindings. It does not reconstruct or reproduce original TypeScript source.

- Generated: 2026-12-23T14:44:45.446Z
- Selector metadata blocks scanned: **258**
- Element/component selector definitions extracted: **186**
- Attribute-only selector metadata blocks omitted from the element catalog: **72**
- Unique element selectors: **172**
- Application component families: **129**

## Bundle provenance

| Bundle | Bytes | SHA-256 | Selector metadata | Element selectors |
|---|---:|---|---:|---:|
| `137.b12ae6cf932a6e38.js` | 64,130 | `887493acfe5fc6c93634bf1a16accf8ded5cdf1ae97122360d67dcf233517c17` | 3 | 3 |
| `177.51c6c837ebd192b5.js` | 32,485 | `129dd911caee0211bd431c1654e229c7227edc799110fcfc3cde7c72322e3cbc` | 1 | 1 |
| `832.bd2a3a59d362eb64.js` | 24,880 | `80ca9664a59174326e910268d50476d649374e0fba438e2fc02f01fffd1b8fb5` | 1 | 1 |
| `main.497d57969ef1c036.js` | 7,638,924 | `45cd035a32677a23232e94a016101bab981bd39064c0e0998af82f59b99f0c7c` | 253 | 181 |

## Component family counts

| Family | Components |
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

## Application component contracts

Child references are inferred from component template/constant metadata. They show composition candidates, not necessarily every runtime branch. Event names are compiled Angular event instructions; they are not a guarantee that a given user action is currently enabled.

### NVIDIA native

| Component | Inputs | Outputs | Composed children | Material/CDK | Event bindings | Style hooks |
|---|---|---|---|---|---|---|
| `nv-accordion` | `list` | `changed` | `nv-divider`, `nv-item-button` | `mat-icon` | `changed`, `clicked` | classes 19; vars 1; rules 35 |
| `nv-ai-chatbox` | — | — | `nv-g-assist`, `nv-microphone-status`, `nv-network-status`, `nv-performance-overlay`, `nv-shadowplay-status`, `nv-statistics-overlay` | — | `changed`, `created`, `mousedown`, `onClosed` | classes 0; vars 0; rules 0 |
| `nv-app-bar` | — | — | — | `mat-icon`, `mat-progress-spinner` | `click` | classes 32; vars 13; rules 61 |
| `nv-browser-item` | `item`, `activeItem`, `noChevron` | — | `nv-virtual-grid-container` | `mat-card`, `mat-card-content`, `mat-icon` | `dblclick`, `selectedItemChange` | classes 5; vars 0; rules 13 |
| `nv-center-pane` | — | — | — | — | — | classes 0; vars 0; rules 0 |
| `nv-client-area` | — | — | — | — | `mousedown` | classes 1; vars 0; rules 1 |
| `nv-divider` | `marginNotReq` | — | — | `mat-divider` | `click` | classes 4; vars 1; rules 9 |
| `nv-dropdown` | `maxHeight`, `disabled`, `input`, `textFont16`, `isBackgroundColorReq`, `dividerIndex`, `selection` | `selectionChanged` | `nv-igo`, `nv-item-button` | `mat-icon`, `mat-menu` | `click`, `clicked`, `menuOpened` | classes 26; vars 3; rules 55 |
| `nv-folder-browser` | `title`, `source`, `placeholder`, `caller`, `disabled`, `external`, `showTitle`, `openFunction`, `files`, `pathLocation` | `clicked`, `selected` | — | `mat-hint` | `click` | classes 35; vars 10; rules 58 |
| `nv-gallery-item` | `item`, `scrolling`, `activeItem`, `thumbSize`, `initialDelay` | — | — | `mat-card`, `mat-card-content`, `mat-icon` | — | classes 12; vars 9; rules 15 |
| `nv-g-assist` | `interactive`, `minimized` | `onClosed`, `onDragOrResizeEnded`, `onResizeStarted` | `igo-g-assist-chat-input-box` | `mat-icon`, `mat-menu` | `click`, `rzStart` | classes 41; vars 8; rules 78 |
| `nv-hig-alert-dialog` | `value`, `dialogData` | — | `nv-igo` | — | — | classes 10; vars 1; rules 11 |
| `nv-hig-bottom-sheet` | `data` | `primaryButtonClick`, `secondaryButtonClick`, `linkClick` | — | `mat-progress-spinner` | — | classes 18; vars 3; rules 56 |
| `nv-hig-carousel` | `items`, `template`, `itemProperty`, `containerLeftMarginStr`, `containerTopMarginStr`, `mobileMode`, `resizeDebounceTime` | — | — | `cdk-virtual-scroll-viewport` | `@higSidebarOpacityAnimation.done`, `focus`, `mouseenter` | classes 15; vars 2; rules 19 |
| `nv-hig-cell-comparison` | `data` | — | — | — | — | classes 5; vars 9; rules 19 |
| `nv-hig-dialog` | `data` | `primaryButtonClick`, `secondaryButtonClick`, `radioButtonClick`, `linkClick` | `nv-hig-cell-comparison`, `nv-hig-progress-circular` | `mat-checkbox`, `mat-icon`, `mat-radio-group` | `click`, `error`, `load`, `swipeleft` | classes 38; vars 3; rules 73 |
| `nv-hig-fullpage-dialog` | `data` | `buttonClick` | — | — | `click` | classes 34; vars 4; rules 57 |
| `nv-hig-list-insert` | `data` | `primaryButtonClicked`, `secondaryButtonClicked`, `iconButtonClicked` | — | `mat-progress-bar` | — | classes 19; vars 4; rules 67 |
| `nv-hig-list-item` | `cardData`, `dialogPanelClass`, `useDifferForUpdate` | `primaryButtonClicked`, `secondaryButtonClicked`, `toggleClicked`, `selectionChanged`, `primaryContextButtonClicked`, `secondaryContextButtonClicked` | `nv-hig-list-item-context`, `nv-hig-list-item-context-cta`, `nv-hig-list-item-core`, `nv-hig-list-item-lead`, `nv-hig-list-item-trail` | `mat-icon` | `click` | classes 4; vars 16; rules 17 |
| `nv-hig-list-item-context` | `cardData` | — | — | `mat-icon` | — | classes 2; vars 5; rules 2 |
| `nv-hig-list-item-context-cta` | `cardData` | `primaryButtonClicked`, `secondaryButtonClicked` | — | `mat-icon` | — | classes 3; vars 2; rules 5 |
| `nv-hig-list-item-core` | `cardData` | — | — | `mat-icon` | — | classes 8; vars 6; rules 8 |
| `nv-hig-list-item-lead` | `cardData` | `checkboxClicked` | `nv-hig-list-item-context`, `nv-hig-list-item-context-cta`, `nv-hig-list-item-trail` | — | `primaryButtonClicked` | classes 13; vars 10; rules 16 |
| `nv-hig-list-item-trail` | `cardData`, `spinnerDiameter`, `dialogPanelClass`, `useDifferForListItemUpdate` | `primaryButtonClicked`, `secondaryButtonClicked`, `toggleClicked`, `selectionChanged` | — | `mat-icon` | — | classes 16; vars 8; rules 42 |
| `nv-hig-marquee` | `tileData`, `useMarqueeScrim`, `phoneMarqueeEnabled`, `mobileMode`, `tvMode`, `dismissRatio`, `enablePaginatorNavigation`, `gradientOverrides`, `overlayOverrides`, `enableAnimation`, `enableContentVisibilityOptimization`, `imageOverrides` | `actionClicked`, `viewAppDetails`, `imageLoadFailure`, `marqueeScrolled`, `paginatorRepositioned`, `initialized`, `beforeChangeSlide`, `marqueeAutoScrollCancelled` | — | — | — | classes 58; vars 56; rules 226 |
| `nv-hig-progress-circular` | `isTv`, `mode`, `value`, `diameter` | — | — | `mat-progress-spinner` | `focus`, `ngModelChange` | classes 6; vars 0; rules 6 |
| `nv-hig-resource-progress-bar` | `resourceType`, `isWarningState`, `resourceRemainingCardData`, `resourceTotalCardData`, `warningMessageData`, `progressValue`, `isFullResourceState` | — | `nv-hig-list-insert`, `nv-hig-list-item` | `mat-icon`, `mat-progress-bar` | `click` | classes 5; vars 1; rules 9 |
| `nv-hig-rotary` | `input`, `disabled`, `initialState`, `continuous` | `selectionChanged` | — | `mat-checkbox`, `mat-divider`, `mat-icon`, `mat-option`, `mat-progress-spinner`, `mat-select`, `mat-slide-toggle` | `change`, `click`, `keydown.arrowleft`, `ngModelChange`, `selectionChange`, `selectionChanged` | classes 10; vars 4; rules 10 |
| `nv-hig-sidebar` | `expandable`, `showBorder`, `enlargeFocusedItem`, `gradientOnFocusedItem`, `showBorderOnSelectedItem`, `hideAccountItemWhenCollapsed`, `expand`, `currentSelectedItem`, `accountInfoSidebarItem`, `pageNavSidebarItems`, `modalNavSidebarItems` | `itemClicked` | — | `mat-icon` | `click`, `focus` | classes 33; vars 55; rules 106 |
| `nv-hig-slider` | `min`, `max`, `step`, `default`, `disabled`, `thumbLabel`, `animating`, `tickInterval`, `value`, `valueEntry`, `formatTextAs` | `valueChange`, `change`, `input` | `nv-hig-cell-comparison` | `mat-divider`, `mat-icon`, `mat-progress-spinner`, `mat-slider` | `click`, `input`, `valueChange` | classes 6; vars 1; rules 8 |
| `nv-hig-table-comparison` | `columns` | `columnActionClick` | — | — | — | classes 14; vars 14; rules 49 |
| `nv-hig-three-quarter-sheet` | `data` | `primaryButtonClick`, `secondaryButtonClick`, `radioButtonClick`, `augmentedButtonClick`, `linkClick` | `nv-hig-cell-comparison` | `mat-progress-spinner` | — | classes 25; vars 3; rules 66 |
| `nv-igo` | — | — | `igo-input-control`, `igo-nv-grid`, `nv-gallery-item`, `nv-item-button`, `nv-osc-notifier`, `nv-osd`, `nv-virtual-grid-item` | `cdk-virtual-scroll-viewport` | `click`, `clicked`, `keydown` | classes 1; vars 0; rules 2 |
| `nv-information-dialog` | — | — | `gfn-network-completed`, `gfn-network-icons`, `gfn-network-test-error`, `gfn-network-tips`, `gfn-nw-test-button-placer` | `mat-tab`, `mat-tab-group` | `close`, `tryAgain` | classes 32; vars 8; rules 93 |
| `nv-input` | `textMaxLength`, `text`, `disabled`, `characterCounter`, `readonly`, `tabindex`, `placeholderText`, `isColorCode`, `defaultColorCode` | `textChange`, `stringChange`, `focus`, `blur` | — | `mat-icon` | `change`, `click`, `ngModelChange` | classes 1; vars 2; rules 5 |
| `nv-item-button` | `svgIcon`, `urlIcon`, `iconOnRight`, `disabled`, `focusEnabled`, `titleString`, `titleArg`, `tooltip`, `subTitle`, `subTitleArg`, `chevron`, `subtitleVisible`, `secondButton`, `mainMenuUse`, `subText`, `titleFontBold`, `rotaryButtonSub`, `tvRightIconExtraPadding`, `tabindex`, `alignEnlargeFont`, `applyGeometry` | `clicked`, `secondButtonclicked` | — | `mat-icon` | `click` | classes 38; vars 11; rules 93 |
| `nv-keyboard` | — | — | `nv-hig-dialog` | `mat-progress-spinner` | `keydown.escape`, `load`, `primaryButtonClick` | classes 11; vars 0; rules 14 |
| `nv-keyboard-hint` | — | — | `nv-keyboard` | `mat-icon` | — | classes 4; vars 3; rules 8 |
| `nv-main-menu-item` | `icon`, `titleString`, `subTitle`, `subTitleArg`, `disabled`, `subtitleVisible`, `sidePaddingRotary`, `iconExtraPaddingTop` | — | `nv-divider`, `nv-item-button`, `nv-recent-view`, `nv-rotary` | `mat-icon`, `mat-slide-toggle` | `change`, `clicked`, `selectionChanged` | classes 22; vars 3; rules 41 |
| `nv-microphone-status` | — | `changed` | `nv-divider` | `mat-icon` | — | classes 12; vars 0; rules 36 |
| `nv-network-status` | — | `changed` | — | — | — | classes 12; vars 2; rules 45 |
| `nv-osc-notifier` | — | — | — | `mat-icon` | — | classes 20; vars 7; rules 50 |
| `nv-osd` | — | — | — | — | — | classes 15; vars 0; rules 20 |
| `nv-performance-overlay` | — | `created` | — | — | — | classes 36; vars 0; rules 82 |
| `nv-preview-meme` | — | — | — | `mat-icon` | `click` | classes 5; vars 0; rules 5 |
| `nv-radio-button` | `selection`, `input`, `disabled` | `changedSelection` | — | `mat-radio-button`, `mat-radio-group` | `ngModelChange` | classes 1; vars 0; rules 1 |
| `nv-ranged-slider` | `leftPosition`, `rightPosition`, `value`, `step`, `disabled`, `disableTrim` | `leftPositionChange`, `rightPositionChange`, `valueChange` | `nv-input`, `nv-slider` | — | `stringChange`, `textChange`, `valueChange` | classes 4; vars 0; rules 6 |
| `nv-recent-view` | — | — | — | — | — | classes 34; vars 1; rules 46 |
| `nv-rotary` | `input`, `subTitle`, `subTitleArg`, `disabled`, `width`, `title`, `initialState`, `continuous`, `svgIcon` | `selectionChanged` | `nv-item-button` | — | `clicked`, `keydown.arrowleft` | classes 25; vars 8; rules 37 |
| `nv-shadowplay-status` | `mode` | `changed` | — | `mat-icon` | — | classes 12; vars 0; rules 37 |
| `nv-shortcut` | `shortcutName`, `shortcutNameParams`, `dimmed`, `shortcutString`, `deviceOS` | `shortcutData` | `nv-divider`, `nv-item-button` | — | `click`, `clicked`, `shortcutData` | classes 13; vars 3; rules 27 |
| `nv-sidebar` | — | — | `nv-app-bar` | — | `mousedown` | classes 5; vars 3; rules 6 |
| `nv-slider` | `min`, `max`, `value`, `step`, `defaultValue`, `rangeMin`, `rangeMax`, `ticks`, `activeTrackHidden`, `onlyThumbs`, `snapToDefault`, `skipSnapWhenKbInput`, `setWidthOnMin`, `noTickText`, `colorLeftActive`, `disabled` | `valueChange` | `nv-virtual-grid-item` | `mat-divider` | `focus` | classes 9; vars 4; rules 20 |
| `nv-statistics-overlay` | — | `changed` | — | `mat-icon` | — | classes 66; vars 0; rules 159 |
| `nv-survey` | `nvSize`, `nvContainerSize`, `nvErrorSize`, `nvSource`, `failSilently`, `isSurveyError` | `continue`, `nvOnClose`, `nvOnSend` | — | — | `keyup.esc` | classes 12; vars 2; rules 36 |
| `nv-virtual-grid-container` | `itemHeight`, `itemWidth`, `marginBottom`, `marginRight`, `multiSelect`, `template`, `useFocusOutline`, `showFocusAlways`, `chunkFileMetadata`, `stickyHeaders`, `topBottomPad`, `rightMarginReq`, `selectedItem`, `items` | `selectedItemChange`, `multiSelectMode`, `multiSelectList` | — | `cdk-virtual-scroll-viewport`, `mat-icon` | `click`, `keydown`, `scrolledIndexChange` | classes 10; vars 2; rules 18 |
| `nv-virtual-grid-item` | `itemWidth`, `itemHeight`, `multiSelectAvailable`, `multiSelectModeOn`, `useOutline`, `selectedItemIndex`, `showFocusAlways`, `item` | — | `nv-hig-slider`, `nv-item-button`, `nv-preview-meme`, `nv-ranged-slider` | `mat-icon`, `mat-progress-spinner` | `click`, `clicked`, `input`, `keydown`, `leftPositionChange`, `loadeddata`, `mousedown`, `mouseenter`, `valueChange` | classes 11; vars 4; rules 13 |

### In-Game Overlay

| Component | Inputs | Outputs | Composed children | Material/CDK | Event bindings | Style hooks |
|---|---|---|---|---|---|---|
| `igo-audio` | — | — | `nv-divider`, `nv-dropdown`, `nv-hig-slider`, `nv-item-button` | `mat-icon`, `mat-slide-toggle` | `change`, `clicked`, `ngModelChange`, `selectionChanged`, `valueChange` | classes 34; vars 1; rules 58 |
| `igo-browser` | — | — | `nv-divider`, `nv-folder-browser` | `mat-checkbox`, `mat-progress-bar`, `mat-progress-spinner` | `change`, `clicked`, `ngModelChange` | classes 31; vars 2; rules 33 |
| `igo-debug` | — | — | `nv-dropdown` | `mat-icon` | `click`, `selectionChanged` | classes 31; vars 1; rules 39 |
| `igo-filter-editbox` | `control`, `filter` | — | `igo-filter-slider`, `nv-divider`, `nv-dropdown`, `nv-input`, `nv-item-button`, `nv-radio-button` | `mat-accordion`, `mat-expansion-panel`, `mat-expansion-panel-header`, `mat-icon`, `mat-menu`, `mat-slide-toggle` | `change`, `changedSelection`, `click`, `clicked`, `ngModelChange`, `selectionChanged`, `textChange` | classes 0; vars 0; rules 0 |
| `igo-filter-slider` | `control`, `filter`, `disabled` | — | `nv-hig-slider` | — | `input` | classes 6; vars 5; rules 8 |
| `igo-gallery` | — | — | — | `mat-icon` | — | classes 65; vars 4; rules 144 |
| `igo-gamepad-control-hint` | `hint`, `svgIcon` | — | — | `mat-icon` | — | classes 6; vars 1; rules 11 |
| `igo-gameplay` | `bitRate` | `bitRateChange` | — | `mat-slide-toggle` | — | classes 67; vars 8; rules 130 |
| `igo-g-assist-chart-dialog` | — | — | — | `mat-icon` | `cdkDragEnded`, `click` | classes 8; vars 0; rules 7 |
| `igo-g-assist-chart-element` | `onLoad`, `expanded`, `rawData`, `chartData`, `chartOptions` | — | — | `mat-icon` | `click` | classes 4; vars 0; rules 10 |
| `igo-g-assist-chat-input-box` | `chatInputCallback`, `chatHistory`, `asrHotkey`, `disabled`, `capturingASR`, `waitingOnASR`, `isASRReady`, `isInteractive` | — | `igo-g-assist-chat-input-message`, `igo-g-assist-chat-output-message` | `mat-icon` | `click`, `keydown` | classes 12; vars 4; rules 49 |
| `igo-g-assist-chat-input-message` | `inputQuery`, `isInteractive` | — | — | `mat-icon` | `click` | classes 11; vars 3; rules 27 |
| `igo-g-assist-chat-output-message` | `onLoad`, `responseStr`, `chartData`, `chartOptions`, `imageData`, `isLoading`, `messageData`, `messageHtml`, `isInteractive` | — | — | — | — | classes 26; vars 2; rules 67 |
| `igo-g-assist-image-dialog` | — | — | — | `mat-icon` | `click` | classes 10; vars 0; rules 10 |
| `igo-g-assist-image-element` | `image`, `onLoad`, `expanded` | — | `igo-g-assist-chart-element` | `mat-icon` | `click`, `load` | classes 3; vars 0; rules 7 |
| `igo-gassist-settings-menu` | — | — | `nv-divider`, `nv-dropdown`, `nv-gallery-item`, `nv-rotary`, `nv-virtual-grid-container` | `mat-accordion`, `mat-checkbox`, `mat-expansion-panel`, `mat-expansion-panel-header`, `mat-icon`, `mat-slide-toggle` | `change`, `click`, `multiSelectMode`, `ngModelChange`, `opened`, `selectedItemChange`, `selectionChanged` | classes 29; vars 1; rules 34 |
| `igo-general` | — | — | `nv-divider` | `mat-accordion`, `mat-checkbox`, `mat-expansion-panel`, `mat-expansion-panel-header`, `mat-icon` | `change`, `click`, `ngModelChange` | classes 35; vars 1; rules 62 |
| `igo-highlights` | — | — | `nv-divider`, `nv-hig-slider`, `nv-input`, `nv-rotary` | `mat-icon`, `mat-slide-toggle` | `change`, `input`, `ngModelChange`, `selectionChanged`, `textChange` | classes 40; vars 1; rules 63 |
| `igo-hud` | — | — | `nv-divider`, `nv-rotary` | `mat-checkbox` | `change`, `ngModelChange` | classes 57; vars 9; rules 160 |
| `igo-input-control` | — | — | — | `mat-icon` | — | classes 4; vars 0; rules 4 |
| `igo-interactive-persistent-overlay` | — | — | — | — | — | classes 0; vars 0; rules 0 |
| `igo-ngx` | — | — | — | `mat-icon` | — | classes 38; vars 1; rules 68 |
| `igo-notifications` | — | — | — | `mat-slide-toggle` | `change`, `ngModelChange` | classes 31; vars 5; rules 40 |
| `igo-nv-grid` | — | — | `igo-input-control` | — | — | classes 4; vars 2; rules 4 |
| `igo-performance` | — | — | `nv-divider`, `nv-folder-browser`, `nv-item-button`, `nv-rotary` | `mat-slide-toggle` | `change`, `clicked`, `ngModelChange`, `selectionChanged` | classes 41; vars 1; rules 66 |
| `igo-performance-metrics-menu` | — | — | `nv-rotary` | — | `selectionChanged` | classes 36; vars 1; rules 64 |
| `igo-preview` | — | — | `nv-item-button` | `mat-icon` | — | classes 29; vars 8; rules 51 |
| `igo-reflex-analyzer` | — | — | — | — | — | classes 34; vars 1; rules 55 |
| `igo-settings` | — | — | `nv-divider`, `nv-item-button` | `mat-checkbox` | `change`, `clicked`, `ngModelChange` | classes 29; vars 1; rules 35 |
| `igo-settings-base` | — | — | `nv-divider`, `nv-item-button` | — | `clicked` | classes 0; vars 0; rules 0 |
| `igo-shortcuts` | — | — | `nv-hig-slider` | `mat-icon` | `valueChange` | classes 31; vars 1; rules 60 |
| `igo-storage` | — | — | `nv-divider`, `nv-folder-browser`, `nv-hig-slider`, `nv-rotary` | `mat-icon`, `mat-slide-toggle` | `change`, `keydown`, `ngModelChange`, `selectionChanged`, `valueChange` | classes 35; vars 1; rules 43 |
| `igo-system` | — | — | `nv-divider`, `nv-hig-slider`, `nv-rotary` | `mat-slide-toggle` | `change`, `input`, `ngModelChange`, `selectionChanged`, `valueChange` | classes 41; vars 8; rules 66 |
| `igo-video` | — | — | `nv-divider`, `nv-rotary` | `mat-icon` | `selectionChanged` | classes 45; vars 1; rules 76 |

### GeForce NOW

| Component | Inputs | Outputs | Composed children | Material/CDK | Event bindings | Style hooks |
|---|---|---|---|---|---|---|
| `gfn-content-rating` | `contentRatings` | — | `gfn-small-landscape-loader` | `mat-icon`, `mat-progress-bar` | — | classes 10; vars 0; rules 18 |
| `gfn-ecom-dialog` | — | — | `gfn-join-now`, `gfn-membership-not-updated`, `gfn-membership-refresh-error`, `gfn-membership-update-progress`, `gfn-playtime-not-updated`, `gfn-playtime-update-progress` | `mat-icon` | `click` | classes 7; vars 2; rules 24 |
| `gfn-join-now` | `data` | `primaryButtonClicked`, `closeButtonClicked`, `loginButtonClicked` | — | `mat-icon` | `click` | classes 15; vars 2; rules 67 |
| `gfn-login-bridge-state` | — | — | — | — | — | classes 15; vars 0; rules 43 |
| `gfn-membership-not-updated` | `data` | `closeButtonClicked` | — | `mat-icon` | `click` | classes 15; vars 2; rules 67 |
| `gfn-membership-refresh-error` | `data` | `closeButtonClicked` | — | `mat-icon` | `click` | classes 17; vars 2; rules 69 |
| `gfn-membership-update-progress` | `data` | `primaryButtonClicked`, `closeButtonClicked` | — | — | `click` | classes 15; vars 2; rules 67 |
| `gfn-network-completed` | `nvTestData`, `isHandset` | — | — | — | — | classes 90; vars 5; rules 401 |
| `gfn-network-dialog-state` | — | `buttonClicked` | — | — | — | classes 90; vars 5; rules 401 |
| `gfn-network-icons` | `progressState`, `nvTestData`, `maxDisplayState`, `isWebRtcNetworkTest` | — | `gfn-server-status-link` | `mat-icon` | — | classes 90; vars 5; rules 401 |
| `gfn-network-test` | `nvClientApp`, `networkTestResult`, `cmsId` | — | `gfn-network-test-analyzer` | — | — | classes 90; vars 5; rules 401 |
| `gfn-network-test-analyzer` | `data` | — | `gfn-small-landscape-loader` | — | `click` | classes 18; vars 7; rules 96 |
| `gfn-network-test-dialog` | — | — | `gfn-network-test`, `gfn-network-test-warning` | `mat-icon` | — | classes 0; vars 0; rules 0 |
| `gfn-network-test-error` | `networkTestErrorText`, `zoneName`, `showFirewallHelpLink`, `firewallHelpUrl`, `firewallHelpShortUrl`, `firewallLinkText`, `nvClient` | `tryAgain`, `close`, `continue` | `gfn-network-test-warning`, `gfn-server-status-link` | `mat-icon` | `click` | classes 90; vars 5; rules 401 |
| `gfn-network-test-warning` | `warningInfo` | — | — | `mat-icon` | `click` | classes 90; vars 5; rules 401 |
| `gfn-network-tips` | `networkConditionsData` | — | — | `mat-checkbox`, `mat-divider`, `mat-icon` | `click`, `ngModelChange` | classes 7; vars 2; rules 20 |
| `gfn-nw-test-button-placer` | `placementCriteria` | `tryAgain`, `close`, `continue` | `gfn-content-rating` | `mat-icon`, `mat-progress-bar` | `click` | classes 6; vars 2; rules 25 |
| `gfn-oobe` | — | `agreeButtonClicked` | `gfn-oobe-welcome` | — | `agreeButtonClick` | classes 5; vars 2; rules 22 |
| `gfn-oobe-welcome` | `tvMode` | `agreeButtonClick` | — | `mat-icon` | `click`, `orientationchange`, `scroll` | classes 16; vars 4; rules 48 |
| `gfn-playtestlive-error` | `primaryButton` | `primaryButtonClick` | — | — | `click` | classes 3; vars 0; rules 3 |
| `gfn-playtestlive-feedbackhig` | `primaryButton` | `primaryButtonClick` | — | `mat-divider`, `mat-icon`, `mat-progress-spinner` | `click`, `scroll` | classes 4; vars 0; rules 4 |
| `gfn-playtestlive-microphonepreview` | `primaryButton` | `primaryButtonClick` | — | `mat-checkbox`, `mat-option`, `mat-progress-bar`, `mat-progress-spinner`, `mat-select` | `change`, `ngModelChange`, `selectionChange`, `valueChange` | classes 12; vars 0; rules 16 |
| `gfn-playtestlive-permissionhig` | `primaryButton` | `primaryButtonClick`, `secondaryButtonClick` | — | `mat-option` | `click` | classes 3; vars 0; rules 3 |
| `gfn-playtestlive-webcampreview` | — | `secondaryButtonClick` | — | `mat-checkbox`, `mat-option`, `mat-select` | `change`, `ngModelChange`, `selectionChange`, `valueChange` | classes 15; vars 0; rules 20 |
| `gfn-playtime-not-updated` | `data` | `closeButtonClicked` | — | — | `click` | classes 15; vars 2; rules 67 |
| `gfn-playtime-update-progress` | `data` | `primaryButtonClicked`, `closeButtonClicked` | — | `mat-icon` | `click` | classes 15; vars 2; rules 67 |
| `gfn-pwa-setup-guidance` | — | — | `gfn-join-now`, `gfn-membership-not-updated`, `gfn-membership-refresh-error`, `gfn-membership-update-progress`, `gfn-playtime-not-updated`, `gfn-playtime-update-progress` | — | `click`, `closeButtonClicked`, `primaryButtonClicked` | classes 9; vars 0; rules 15 |
| `gfn-server-status-link` | — | — | `gfn-network-completed`, `gfn-network-icons`, `gfn-network-test-analyzer`, `gfn-network-test-error`, `gfn-network-tips`, `gfn-nw-test-button-placer` | `mat-tab`, `mat-tab-group` | `close`, `tryAgain` | classes 90; vars 5; rules 401 |
| `gfn-small-landscape-loader` | `loadingScreensData`, `showVideo`, `showHeaderSection`, `canShowRating`, `showSessionCleanupDesc`, `contentRatings`, `showUpsellCta`, `canHardUpsell` | `clickUpgradeButton`, `clickViewAccountButton` | — | — | `load` | classes 10; vars 0; rules 8 |
| `gfn-uds-graph` | `min`, `max`, `score`, `label`, `level` | — | — | `mat-icon` | — | classes 12; vars 15; rules 18 |
| `gfn-uds-score-container` | `saScores` | — | — | `mat-accordion`, `mat-checkbox`, `mat-expansion-panel`, `mat-expansion-panel-header`, `mat-icon`, `mat-panel-title`, `mat-progress-spinner` | `click`, `ngModelChange`, `opened` | classes 10; vars 11; rules 20 |
| `gfn-uds-ui` | `launchSource`, `response` | `udsUIClosed` | — | `mat-icon` | `click` | classes 30; vars 30; rules 53 |

### Application shell

| Component | Inputs | Outputs | Composed children | Material/CDK | Event bindings | Style hooks |
|---|---|---|---|---|---|---|
| `app-filter-section` | `filterStack`, `currentSlotIndex`, `setUseCase` | — | `nv-divider`, `nv-igo`, `nv-input` | — | `click`, `textChange` | classes 38; vars 9; rules 140 |
| `app-game-filters` | — | — | `app-filter-section`, `nv-divider`, `nv-dropdown`, `nv-hig-slider`, `nv-item-button` | `mat-accordion`, `mat-expansion-panel`, `mat-expansion-panel-header`, `mat-icon`, `mat-slide-toggle` | `change`, `click`, `clicked`, `input`, `keydown`, `ngModelChange`, `selectionChanged` | classes 38; vars 4; rules 57 |
| `app-instant-replay` | — | — | `nv-item-button` | `mat-slide-toggle` | `change`, `clicked`, `ngModelChange` | classes 29; vars 2; rules 32 |
| `app-main-menu` | — | — | `nv-divider`, `nv-item-button`, `nv-main-menu-item` | `mat-radio-button` | `change` | classes 34; vars 4; rules 46 |
| `app-photo-mode` | — | — | — | — | `mousedown` | classes 53; vars 4; rules 98 |
| `app-root` | — | — | `nv-igo` | — | — | classes 0; vars 4; rules 4 |

## Reverse composition index

This index answers which component templates reference a given component selector.

- `app-filter-section` <- `app-game-filters`
- `gfn-content-rating` <- `gfn-nw-test-button-placer`
- `gfn-join-now` <- `gfn-ecom-dialog`, `gfn-pwa-setup-guidance`
- `gfn-membership-not-updated` <- `gfn-ecom-dialog`, `gfn-pwa-setup-guidance`
- `gfn-membership-refresh-error` <- `gfn-ecom-dialog`, `gfn-pwa-setup-guidance`
- `gfn-membership-update-progress` <- `gfn-ecom-dialog`, `gfn-pwa-setup-guidance`
- `gfn-network-completed` <- `gfn-server-status-link`, `nv-information-dialog`
- `gfn-network-icons` <- `gfn-server-status-link`, `nv-information-dialog`
- `gfn-network-test` <- `gfn-network-test-dialog`
- `gfn-network-test-analyzer` <- `gfn-network-test`, `gfn-server-status-link`
- `gfn-network-test-error` <- `gfn-server-status-link`, `nv-information-dialog`
- `gfn-network-test-warning` <- `gfn-network-test-dialog`, `gfn-network-test-error`
- `gfn-network-tips` <- `gfn-server-status-link`, `nv-information-dialog`
- `gfn-nw-test-button-placer` <- `gfn-server-status-link`, `nv-information-dialog`
- `gfn-oobe-welcome` <- `gfn-oobe`
- `gfn-playtime-not-updated` <- `gfn-ecom-dialog`, `gfn-pwa-setup-guidance`
- `gfn-playtime-update-progress` <- `gfn-ecom-dialog`, `gfn-pwa-setup-guidance`
- `gfn-server-status-link` <- `gfn-network-icons`, `gfn-network-test-error`
- `gfn-small-landscape-loader` <- `gfn-content-rating`, `gfn-network-test-analyzer`
- `igo-filter-slider` <- `igo-filter-editbox`
- `igo-g-assist-chart-element` <- `igo-g-assist-image-element`
- `igo-g-assist-chat-input-box` <- `nv-g-assist`
- `igo-g-assist-chat-input-message` <- `igo-g-assist-chat-input-box`
- `igo-g-assist-chat-output-message` <- `igo-g-assist-chat-input-box`
- `igo-input-control` <- `igo-nv-grid`, `nv-igo`
- `igo-nv-grid` <- `nv-igo`
- `nv-app-bar` <- `nv-sidebar`
- `nv-divider` <- `app-filter-section`, `app-game-filters`, `app-main-menu`, `igo-audio`, `igo-browser`, `igo-filter-editbox`, `igo-gassist-settings-menu`, `igo-general`, `igo-highlights`, `igo-hud`, `igo-performance`, `igo-settings`, `igo-settings-base`, `igo-storage`, `igo-system`, `igo-video`, `nv-accordion`, `nv-main-menu-item`, `nv-microphone-status`, `nv-shortcut`
- `nv-dropdown` <- `app-game-filters`, `igo-audio`, `igo-debug`, `igo-filter-editbox`, `igo-gassist-settings-menu`
- `nv-folder-browser` <- `igo-browser`, `igo-performance`, `igo-storage`
- `nv-gallery-item` <- `igo-gassist-settings-menu`, `nv-igo`
- `nv-g-assist` <- `nv-ai-chatbox`
- `nv-hig-cell-comparison` <- `nv-hig-dialog`, `nv-hig-slider`, `nv-hig-three-quarter-sheet`
- `nv-hig-dialog` <- `nv-keyboard`
- `nv-hig-list-insert` <- `nv-hig-resource-progress-bar`
- `nv-hig-list-item` <- `nv-hig-resource-progress-bar`
- `nv-hig-list-item-context` <- `nv-hig-list-item`, `nv-hig-list-item-lead`
- `nv-hig-list-item-context-cta` <- `nv-hig-list-item`, `nv-hig-list-item-lead`
- `nv-hig-list-item-core` <- `nv-hig-list-item`
- `nv-hig-list-item-lead` <- `nv-hig-list-item`
- `nv-hig-list-item-trail` <- `nv-hig-list-item`, `nv-hig-list-item-lead`
- `nv-hig-progress-circular` <- `nv-hig-dialog`
- `nv-hig-slider` <- `app-game-filters`, `igo-audio`, `igo-filter-slider`, `igo-highlights`, `igo-shortcuts`, `igo-storage`, `igo-system`, `nv-virtual-grid-item`
- `nv-igo` <- `app-filter-section`, `app-root`, `nv-dropdown`, `nv-hig-alert-dialog`
- `nv-input` <- `app-filter-section`, `igo-filter-editbox`, `igo-highlights`, `nv-ranged-slider`
- `nv-item-button` <- `app-game-filters`, `app-instant-replay`, `app-main-menu`, `igo-audio`, `igo-filter-editbox`, `igo-performance`, `igo-preview`, `igo-settings`, `igo-settings-base`, `nv-accordion`, `nv-dropdown`, `nv-igo`, `nv-main-menu-item`, `nv-rotary`, `nv-shortcut`, `nv-virtual-grid-item`
- `nv-keyboard` <- `nv-keyboard-hint`
- `nv-main-menu-item` <- `app-main-menu`
- `nv-microphone-status` <- `nv-ai-chatbox`
- `nv-network-status` <- `nv-ai-chatbox`
- `nv-osc-notifier` <- `nv-igo`
- `nv-osd` <- `nv-igo`
- `nv-performance-overlay` <- `nv-ai-chatbox`
- `nv-preview-meme` <- `nv-virtual-grid-item`
- `nv-radio-button` <- `igo-filter-editbox`
- `nv-ranged-slider` <- `nv-virtual-grid-item`
- `nv-recent-view` <- `nv-main-menu-item`
- `nv-rotary` <- `igo-gassist-settings-menu`, `igo-highlights`, `igo-hud`, `igo-performance`, `igo-performance-metrics-menu`, `igo-storage`, `igo-system`, `igo-video`, `nv-main-menu-item`
- `nv-shadowplay-status` <- `nv-ai-chatbox`
- `nv-slider` <- `nv-ranged-slider`
- `nv-statistics-overlay` <- `nv-ai-chatbox`
- `nv-virtual-grid-container` <- `igo-gassist-settings-menu`, `nv-browser-item`
- `nv-virtual-grid-item` <- `nv-igo`, `nv-slider`

## High-value reuse candidates

| Component | Contract / behavior evidence | Recommendation |
|---|---|---|
| nv-item-button | Navigation/action row; icon, title, subtitle, disabled, tooltip, chevron, focus and geometry inputs; click outputs | Reuse for native menu/settings rows before replacing visually |
| nv-input | Text, length, readonly/disabled and placeholder inputs; text/string/focus/blur outputs | Reuse for form fields; wrap only to standardize labels/validation |
| nv-dropdown | Selection input/output; template references matMenu and CDK focus monitor | Reuse for menus where its selection semantics match |
| nv-slider / nv-hig-slider | Value/range/ticks/step plus focus, pointer and keyboard event handling | Reuse for sliders; do not substitute CSS-only tracks |
| nv-hig-dialog / nv-hig-three-quarter-sheet | Data input and action outputs; focus trap/spatial-navigation markers | Reuse for dialogs and action sheets where contracts match |
| nv-hig-sidebar / nv-sidebar | Navigation collections, router outlets, focus restoration and route transitions | Preserve as navigation shell; customize via inputs/tokens first |
| mat-* | Angular Material implementation primitives used by NVIDIA templates | Use within existing Angular component context; not as a standalone React/Web Component library |

## Interaction and ownership rules

- nv-igo is the IGO root overlay composition. Static template evidence shows notifier, grid, sidebar, OSD and input-control regions. Root CSS is full-viewport and pointer-transparent; interactive child regions must explicitly own pointer input.
- nv-sidebar owns the app bar and nested router outlets, including the named centerPane outlet. It uses spatial-navigation/focus capture helpers and a fixed native sidebar width that changes in TV mode.
- Preserve Angular outputs and two-way form updates together. For example, igo-notifications uses both ngModelChange and change; wiring only one may leave model and service state inconsistent.
- Preserve keyboard, pointer, gamepad/spatial-navigation and focus semantics as a unit. Do not infer that a visible control is usable from markup alone.
- Keep GeForce NOW (gfn-*) web components separate from IGO (igo-*) overlay components. They share bundle/build infrastructure but are different UI domains.
- Keep mat-* and cdk-* as dependencies of the Angular UI. They are not a drop-in library for a different framework.
- The bundle has no adjacent .map or TypeScript source in this project folder. Exact original source, source-level names and comments are not recoverable here.
- Static extraction can describe metadata and composition; live CEF tests are still required for actual focus, hit-testing, animation, keyboard routing and host behavior.

## Next implementation boundary

Recommended Custom UI architecture is a wrapper/composition layer over native NVIDIA components, not a wholesale replacement of the underlying Angular application:

1. Theme layer: scoped CSS custom properties and page-level style namespaces; avoid global changes to Material/IGO geometry.
2. Component wrappers: typed adapters around selected nv-* controls that normalize project-specific labels, state and styling while preserving native outputs.
3. Feature composition: project-owned page components composed from native controls, rather than modifying the vendor bundle.
4. Input adapter: explicit mapping for pointer, keyboard, gamepad/spatial navigation and CEF host focus; do not let a visual wrapper swallow native events.
5. State/API adapter: keep IPC, persistent events and host commands outside presentational components; expose explicit loading/available/error state.

## Validation status

- Completed: static metadata scan, Inputs/Outputs, child-selector references, Material/CDK references, Angular event instruction names and embedded style-hook summaries.
- Not completed: live CEF UI interaction, exhaustive route tracing, keyboard/gamepad regression, pointer hit-testing, accessibility review, rendering comparison, Build staging or deployment.
