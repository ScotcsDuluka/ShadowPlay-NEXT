# NEXT Overlay — Custom UI Reuse Matrix

This matrix translates the static component catalog into practical decisions for Custom UI work. "Reuse" means consume the native Angular component in its existing application context. It does not mean copying or extracting the NVIDIA implementation into another framework.

## Reuse directly

| Component | Evidence in compiled metadata | Recommended use |
|---|---|---|
| nv-item-button | Inputs include icon, title, subtitle, disabled, tooltip, chevron, tabindex and geometry options; outputs clicked and secondButtonclicked | Native menu rows, settings entries and action rows |
| nv-input | Inputs include text, max length, readonly, disabled and placeholder; outputs textChange, stringChange, focus and blur | Text fields and settings input |
| nv-dropdown | Selection input/output, mat-menu dependency and CDK focus-monitor marker | Native dropdown / selection menu |
| nv-slider | Range, step, tick and disabled inputs; valueChange output; host focus binding | Numeric settings and tuning controls |
| nv-hig-slider | Range/value/tick inputs; valueChange, change and input outputs; CDK focus marker | HIG-styled slider where its data contract fits |
| nv-radio-button | selection/input/disabled inputs and changedSelection output | Single-choice settings |
| nv-rotary / nv-hig-rotary | Rotary state, input, disabled and selectionChanged contracts; focus markers | Rotary/gamepad-oriented selection |
| nv-hig-dialog | data input; primary/secondary/radio/link outputs; focus-trap and spatial-navigation markers | Modal confirmations and structured dialogs |
| nv-hig-three-quarter-sheet | data input and primary/secondary/radio/augmented/link outputs | Side sheet / action surface |
| nv-hig-sidebar | Navigation collections, selection state and itemClicked output; spatial-navigation markers | HIG navigation surfaces |
| nv-keyboard | Focus-trapped/spatial-navigation dialog composition | Keyboard shortcut capture / key selection |
| nv-virtual-grid-container | Item/template/geometry/multiselect inputs; selection and multiselect outputs; CDK virtual scroll | Large selectable grids and browser-like lists |
| nv-hig-list-item | Structured list card data, button/toggle/selection/context outputs | Rich settings or content rows |

## Preserve as shell / ownership components

| Component | Why it owns more than appearance | Customization boundary |
|---|---|---|
| nv-igo | Root overlay composition; notifier, grid, sidebar, OSD and input-control regions; keyboard host binding; transparent root hit-testing | Keep the root composition and overlay lifecycle intact; customize child content |
| nv-sidebar | App bar, nested router outlets, named centerPane outlet, focus capture and route animations | Keep navigation/focus ownership; customize page content and approved tokens |
| nv-center-pane | Named route outlet host | Keep route composition contract |
| nv-osd / nv-osc-notifier | Native status and notification presentation | Preserve state/event ownership; theme only through scoped supported tokens |
| igo-settings | Settings navigation composition using native item rows | Add or replace feature pages through route ownership, not a visual-only cloned menu |
| igo-notifications | Uses both ngModelChange and change handling with the notification model | Preserve both model update and service callback behavior |

## Wrap rather than replace

Use project-owned wrapper components when the native control is correct but NEXT Overlay needs a consistent API:

- Label / description / validation wrappers around nv-input.
- Typed option adapters around nv-dropdown.
- Settings-row wrapper around nv-item-button.
- Value formatting and state labels around nv-slider / nv-hig-slider.
- Dialog data builders around nv-hig-dialog and nv-hig-three-quarter-sheet.
- Theme namespace wrappers that set scoped CSS variables without globally changing Material/CDK.

Wrappers must pass native outputs back to the owner, keep disabled/loading/error state truthful, and avoid swallowing focus, pointer or keyboard events.

## Build as project-owned feature composition

Good candidates for custom composition are feature pages, page-specific layouts, status groupings, empty states, read-only summaries, and project-specific navigation content.

Keep these compositions inside the existing Angular routing and shell lifecycle. They should consume native NVIDIA controls and leave API/Host operations in a state adapter rather than placing direct cefQuery calls inside presentational controls.

## Avoid

- Rebuilding nv-item-button, nv-input, dropdowns or sliders in raw HTML/CSS solely to change appearance.
- Replacing the sidebar/router shell with a floating div that does not preserve focus restoration and spatial navigation.
- Using CSS pointer-events rules globally to "fix" an overlay; root and descendants intentionally have different pointer ownership.
- Treating GFN web components (gfn-*) as interchangeable with IGO overlay components (igo-*).
- Using Angular Material/CDK metadata as proof that a component is safe outside its existing Angular injector/theme/runtime.
- Editing the compiled main bundle or changing its SHA-256 to bypass the adapter's guarded patch.

## Suggested project layering

```text
NEXT Overlay Custom UI
├── Theme
│   └── scoped CSS variables / page namespaces
├── Shell integration
│   └── native nv-igo / nv-sidebar / router outlets
├── Native control wrappers
│   └── nv-item-button / nv-input / nv-dropdown / nv-slider / dialogs
├── Feature composition
│   └── project-owned pages and information layouts
├── State adapters
│   └── loading / available / unavailable / error / persisted state
└── Input + host bridge
    └── pointer / keyboard / gamepad / rotary / CEF host commands / persistent IPC
```

## Acceptance gates before shipping

1. Source/unit checks for the custom wrapper or route.
2. CEF route open/close and state reload.
3. Pointer hit-testing on visible and transparent regions.
4. Keyboard navigation, Tab order, Escape and focus restore.
5. Gamepad/spatial-navigation and rotary behavior where present.
6. Dialog stacking and focus trapping.
7. Persistent IPC events and native host command behavior.
8. Visual comparison at target CEF resolution and scaling.
9. Build staging/deployment verification distinct from Project source.
