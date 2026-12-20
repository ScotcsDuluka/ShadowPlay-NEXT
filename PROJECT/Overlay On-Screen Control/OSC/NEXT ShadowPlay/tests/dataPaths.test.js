'use strict';
// Where the NodeAPI shims keep runtime data: the same three roots and the same
// folder rule as the container, the Launcher and the OSC host. Pure functions
// only; nothing here touches a real data folder.
const assert = require('node:assert/strict');
const path = require('node:path');
const test = require('node:test');
const dataPaths = require('../../Backend/shims/data-paths');

const USER = 'C:\\Users\\U\\AppData';
const env = { ProgramData: 'C:\\ProgramData', APPDATA: USER + '\\Roaming', LOCALAPPDATA: USER + '\\Local' };
// App roots: the folder three levels above shims\data-paths.js.
const DEV = 'A:\\ShadowPlay-NEXT\\Production\\Build\\Build-DEV';
const PRODUCT = 'D:\\Build\\Build-Product\\4.10.1002.1 [CBT1]';

test('the data folder follows the tree the program runs from', () => {
  // Product layouts use the plain folder: a promoted DEV snapshot needs no rebuild.
  for (const root of ['C:\\Program Files\\Duluka Studios\\ShadowPlay NEXT', 'c:\\x\\shadowplay next',
                      'C:\\Build\\Build-Product\\4.10.1002.1 [CBT1]', 'C:\\X\\0.0.0.1 [OBT1]\\'])
    assert.equal(dataPaths.dataFolderForTree(root), 'ShadowPlay NEXT', root);
  // A development tree never touches Product data, whatever it is called.
  for (const root of ['A:\\ShadowPlay-NEXT\\Production\\Build\\Build-DEV', 'C:\\X\\ShadowPlay NEXT dev',
                      'C:\\X\\4.10.1002.1', 'C:\\X\\4.10.1002.1 CBT1', 'C:\\X\\4.10.1002.1 []',
                      'C:\\X\\4.10.1 [CBT1]', 'C:\\X\\Build-Test', 'C:\\X\\Manager-OSC-20261221-003000', 'C:\\', ''])
    assert.equal(dataPaths.dataFolderForTree(root), 'ShadowPlay NEXT DEV', root);
  assert.equal(dataPaths.dataFolderForTree('C:\\Build\\Build-TEST'), 'ShadowPlay NEXT TEST');
});

test('without a sandbox the three roots are the system folders of this tree', () => {
  assert.deepEqual(dataPaths.dataRoots({ appRoot: DEV, env }), {
    folder: 'ShadowPlay NEXT DEV',
    shared: 'C:\\ProgramData\\ShadowPlay NEXT DEV',
    roaming: USER + '\\Roaming\\ShadowPlay NEXT DEV',
    local: USER + '\\Local\\ShadowPlay NEXT DEV',
  });
  assert.deepEqual(dataPaths.dataRoots({ appRoot: PRODUCT, env }), {
    folder: 'ShadowPlay NEXT',
    shared: 'C:\\ProgramData\\ShadowPlay NEXT',
    roaming: USER + '\\Roaming\\ShadowPlay NEXT',
    local: USER + '\\Local\\ShadowPlay NEXT',
  });
  // Missing environment variables fall back to the standard profile folders.
  const bare = dataPaths.dataRoots({ appRoot: DEV, env: {} });
  const home = require('node:os').homedir();
  assert.equal(bare.shared, 'C:\\ProgramData\\ShadowPlay NEXT DEV');
  assert.equal(bare.roaming, path.join(home, 'AppData', 'Roaming', 'ShadowPlay NEXT DEV'));
  assert.equal(bare.local, path.join(home, 'AppData', 'Local', 'ShadowPlay NEXT DEV'));
});

test('SHADOWPLAY_NEXT_DATA replaces the system roots; a relative value is ignored', () => {
  assert.deepEqual(dataPaths.dataRoots({ appRoot: DEV, env: Object.assign({}, env, { SHADOWPLAY_NEXT_DATA: 'D:\\Sandbox' }) }), {
    folder: 'ShadowPlay NEXT DEV',
    shared: 'D:\\Sandbox\\ProgramData\\ShadowPlay NEXT DEV',
    roaming: 'D:\\Sandbox\\Roaming\\ShadowPlay NEXT DEV',
    local: 'D:\\Sandbox\\Local\\ShadowPlay NEXT DEV',
  });
  for (const ignored of ['relative\\path', '\\root-only', '', undefined]) {
    const roots = dataPaths.dataRoots({ appRoot: DEV, env: Object.assign({}, env, { SHADOWPLAY_NEXT_DATA: ignored }) });
    assert.equal(roots.local, USER + '\\Local\\ShadowPlay NEXT DEV', String(ignored));
  }
});

test('the live module resolves from this source tree, four folders above the shims', () => {
  // <root>\Overlay On-Screen Control\OSC\Backend\shims, seen from the tests folder.
  assert.equal(dataPaths.appRoot, path.resolve(__dirname, '..', '..', '..', '..'));
  // The source tree is a development tree, whatever the folder is called.
  assert.equal(dataPaths.folder, 'ShadowPlay NEXT DEV');
  assert.equal(dataPaths.sharedFile('OverlayControl.token'),
    path.join(process.env.ProgramData || 'C:\\ProgramData', 'ShadowPlay NEXT DEV', 'OverlayControl.token'));
  assert.equal(dataPaths.roamingFile('OSC.json'),
    path.join(process.env.APPDATA, 'ShadowPlay NEXT DEV', 'OSC.json'));
  assert.equal(dataPaths.localFile('Logs'),
    path.join(process.env.LOCALAPPDATA, 'ShadowPlay NEXT DEV', 'Logs'));
});
