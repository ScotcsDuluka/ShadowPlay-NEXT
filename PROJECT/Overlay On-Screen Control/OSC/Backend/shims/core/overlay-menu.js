'use strict';
const readBody = require('../base/read-json-body.js');

function mainViewData(state, loadSettings) {
  const settings = loadSettings();
  return {
    instantReplayEnabled: state.irEnabled,
    instantReplayRunning: state.irRunning,
    manualRecordEnabled: false,
    broadcastProvider: settings.broadcastPreference.provider,
    webcamPresent: state.webcamPresent,
    webcamShown: state.webcamEnable,
    micPresentCount: state.micPresent ? 1 : 0,
    micMode: settings.microphone.mode,
    audioMode: settings.audio.mode,
    coplayEnabled: state.coplay,
  };
}

function registerMenu(app, state, loadSettings) {
  app.post('/ShadowPlay/v.1.0/OSC/MainView', function (req, res, next) {
    // Explicit legacy test mode retains the original simulated gateway.
    if (process.env.NV_CONTAINER_TEST_MODE === '1') return next();
    respondMainView(req, res, state, loadSettings);
  });
}

function respondMainView(req, res, state, loadSettings) {
  readBody(req, function (body) {
    if (!body || typeof body !== 'object' || Array.isArray(body)) {
      res.status(400).json({ type: 'Error', code: 4, codeText: 'ET_INVALID_DATA',
        message: 'MainView requires a JSON object' });
      return;
    }
    // Snapshot only: do not wait for the capture engine or legacy status port.
    res.status(200).json(mainViewData(state, loadSettings));
  });
}

function registerInterface(app) {
  app.get('/Duluka/v.1.0/OSC/Interface', function (req, res) {
    res.json({ fullInterface: true, navigationEnabled: true, preferencesEnabled: true, gameEditorsRequireSupportedGame:true,
      menus: ['Screenshot', 'Ansel', 'Mods', 'InstantReplay', 'ManualRecord',
        'Stream', 'Broadcast', 'Performance', 'Gallery', 'Mic', 'Camera', 'Preferences', 'QuietMode2'],
      editorRoutes: { Ansel: 'nvcamera', Mods: 'mods' } });
  });
}

module.exports = { registerMenu, registerInterface, respondMainView };