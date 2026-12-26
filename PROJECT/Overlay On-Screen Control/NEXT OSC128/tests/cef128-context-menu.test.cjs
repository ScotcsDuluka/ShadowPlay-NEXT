'use strict';
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),test=require('node:test');
const src=fs.readFileSync(path.join(__dirname,'..','src','CEF','OscCefBrowser.inc'),'utf8');
test('overlay client suppresses the browser-owned context menu via CEF',()=>{
  assert.match(src,/class OscClient[\s\S]{0,400}public CefContextMenuHandler/);
  assert.match(src,/GetContextMenuHandler\(\) override \{ return this; \}/);
  assert.match(src,/void OnBeforeContextMenu\([\s\S]{0,300}if \(model\) model->Clear\(\);/);
});