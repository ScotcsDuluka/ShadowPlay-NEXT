'use strict';
// Keep ordering explicit: performance and interface precede live Game Filter.
module.exports = function registerOverlayExtensions(app, io, registerInterface) {
  require('../performance-route.js')(app);
  registerInterface(app);
  require('../game-filter-route.js')(app, io);
};