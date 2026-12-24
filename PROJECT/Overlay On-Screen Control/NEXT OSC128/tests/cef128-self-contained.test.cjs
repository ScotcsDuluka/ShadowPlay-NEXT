'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'..'),src=path.join(root,'src'),project=fs.readFileSync(path.join(root,'NEXT OSC128.vcxproj'),'utf8');
test('CEF128 native project owns all required former shared files without OSC73 paths',()=>{
    assert.ok(!/Osc73Dir|NEXT OSC73/.test(project));
    for(const m of project.matchAll(/<(?:ClCompile|ClInclude|ResourceCompile|None) Include="([^"]+)"/g)){
        const relative=m[1].replace(/^\$\(MSBuildProjectDirectory\)[\\/]/,'');
        assert.ok(!relative.includes('$('),m[1]);
        assert.ok(fs.existsSync(path.join(root,relative.replaceAll('\\',path.sep))),m[1]);
    }
    const files=['osc_shared_storage.cpp','osc_shared_storage.h','OscDesktopFrameQueue.h','OscDesktopFps.h','OscAtomicConfigFile.h','OscDataPaths.h','OscRendererPolicy.h','OscFramePublisher/Common/OscD3D9CpuMirrorPolicy.h','OscFramePublisher/Common/OscFrameUtilities.cpp','OscFramePublisher/Common/OscFrameUtilities.h','OscFramePublisher/Common/OscHookTransportPolicy.h','OscFramePublisher/Common/OscPublishCadence.h','OscFramePublisher/OscD3D9FramePublisher/OscD3D9FramePublisher.cpp','OscFramePublisher/OscD3D9FramePublisher/OscD3D9FramePublisher.h','OscFramePublisher/OscD3D9ExFramePublisher/OscD3D9ExFramePublisher.cpp','OscFramePublisher/OscD3D9ExFramePublisher/OscD3D9ExFramePublisher.h','OscFramePublisher/OscD3D11FramePublisher/OscD3D11FramePublisher.cpp','OscFramePublisher/OscD3D11FramePublisher/OscD3D11FramePublisher.h'];
    for(const file of files){const full=path.join(src,file);assert.ok(fs.existsSync(full),file);for(const m of fs.readFileSync(full,'utf8').matchAll(/^\s*#include\s+"(\.\.[^"]+)"/gm)){assert.ok(fs.existsSync(path.resolve(path.dirname(full),m[1])),file+' '+m[1]);}}
    assert.ok(fs.existsSync(path.join(root,'NVIDIA ShadowPlay.ico')));
    assert.equal(JSON.parse(fs.readFileSync(path.join(root,'default-OSC.json'),'utf8')).backend.port,59014);
});
test('native host routes only IPC/control, frontend owned by NEXT Helper, CEF128 runtime only',()=>{
    const core=fs.readFileSync(path.join(src,'Base/OscHostCore.inc'),'utf8'),local=fs.readFileSync(path.join(src,'Communication/OscLocalServices.inc'),'utf8'),app=fs.readFileSync(path.join(src,'Base/OscCefAppAndEntry.inc'),'utf8'),cef=fs.readFileSync(path.join(src,'CEF/OscCefBrowser.inc'),'utf8');
    assert.ok(!core.includes('page_dir')&&!core.includes('NEXT ShadowPlay'));
    assert.ok(!local.includes('page_dir')&&!local.includes('MimeOf')&&!local.includes('CreateFileW(full'));
    for(const route of ['/cefquery','/close-event','/toggle','/show','/hide'])assert.ok(local.includes('path == "'+route+'"'),route);
    for(const name of ['ServerThread','ToggleListener'])assert.ok(app.includes('CreateThread(nullptr, 0, '+name));
    assert.ok(local.includes('HTTP/1.1 404 Not Found'));
    assert.ok(cef.includes('http://localhost:59014/next-overlay/osc/index.html'));
    assert.ok(app.includes('L"CEF128"')&&!app.includes('L"CEF"'));
});
