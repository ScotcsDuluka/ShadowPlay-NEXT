'use strict';

// Angular Flex Layout already owns the active parent layout value. Reuse that
// value for newly created fxFlex directives instead of forcing computed-style
// reads during the same change-detection pass. Unknown / external CSS layouts
// still follow the original path, and responsive updates remain subscribed.
const anchor = 'updateWithValue(ke){void 0===this.direction&&(this.direction=this.getFlexFlowDirection(this.parentElement,!1!==this.layoutConfig.addFlexToParent)),void 0===this.wrap&&(this.wrap=this.hasWrap(this.parentElement));const Ae=this.direction,qe=Ae.startsWith("row"),Lt=this.wrap;';
const replacement = 'updateWithValue(ke){if((void 0===this.direction||void 0===this.wrap)&&this.parentElement){const nextParentLayout=this.marshal.getValue(this.parentElement,"layout");const nextParts=typeof nextParentLayout==="string"?nextParentLayout.trim().split(/\\s+/):[];if(nextParts.length<=2&&/^(row|row-reverse|column|column-reverse)$/.test(nextParts[0])&&(nextParts.length===1||/^(wrap|nowrap)$/.test(nextParts[1]))){if(void 0===this.direction)this.direction=nextParts[0];if(void 0===this.wrap)this.wrap=nextParts[1]==="wrap";if(typeof window!=="undefined"&&window.__nextOscLayoutPerf)window.__nextOscLayoutPerf.explicit++}else if(typeof window!=="undefined"&&window.__nextOscLayoutPerf)window.__nextOscLayoutPerf.fallback++}void 0===this.direction&&(this.direction=this.getFlexFlowDirection(this.parentElement,!1!==this.layoutConfig.addFlexToParent)),void 0===this.wrap&&(this.wrap=this.hasWrap(this.parentElement));const Ae=this.direction,qe=Ae.startsWith("row"),Lt=this.wrap;';
module.exports = add => add('reuse explicit parent flex layout to avoid redundant computed-style reads', anchor, replacement);
module.exports.anchor=anchor;
module.exports.replacement=replacement;
