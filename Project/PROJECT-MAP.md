# ShadowPlay-NEXT — Project Map

คู่มือแผนที่ Source code ใต้ `Project/` เพื่อแยกให้ชัดว่าใครเป็นเจ้าของ UI, Hook, backend, capture และ runtime build

## ทางเข้าหลักของเอกสาร

- [แผนผังโครงสร้างแอป](../docs/APP-STRUCTURE.md) — ภาพรวมขอบเขตเจ้าของระบบและเส้นทางหลัก
- [ดัชนีเอกสาร](../docs/README.md) — ลำดับอ่าน คู่มือเจ้าของระบบ และวิธีตีความเอกสารตามวันที่
- [README ภาษาอังกฤษ](../README.md) · [README ภาษาไทย](../README.th.md) — ภาพรวมผลิตภัณฑ์

ข้อมูลความคืบหน้า Defragment ด้านล่างเป็น snapshot ที่ตรวจ source วันที่ 5 พฤศจิกายน 2569; ตัวเลขผลทดสอบเป็นหลักฐานของงาน/Revision ที่ระบุ ไม่ใช่สถานะ runtime ล่าสุดโดยอัตโนมัติ

**ตรวจขอบเขตจาก Source: 22-23 พฤศจิกายน 2569 (2026-11-22), `Stable` — การจัดระเบียบครั้งใหญ่ (ปิดยุค OBT3).** NVIDIA Capture ทั้งโมดูลและ FFmpeg ถูกย้ายไป `Close Project/` (โซนโมดูลที่จะทำใหม่ทั้งระบบ — gitignored, ของเก่า recover ได้จาก git history ที่พาธเดิม); ยุค OBT3 ปิดใน commit `f7ca1f547a`; NVIDIA App overlay port ถูกยกเลิกแล้ว — osc UI เก่ากลับมาใช้งานตามเดิม (archive ที่ `NodeAPI/osc-legacy/`) และ osc/ ใช้ระบบ generated profile pages (`Module/Core/build-profiles.cjs` เจนจาก `index.legacy.html` — ห้ามแก้ index.html มือ); Launcher เดินเครื่อง CBT1 native lane + hardening/P6 suite แล้ว; Container/Gateway/Ansel policy/Tester M-9 อัปเดตผ่าน commit แยกธีม. **งานค้างที่ต้องรู้:** `build-dev.ps1` ยัง stage FFmpeg จาก `Project\FFmpeg` เดิม (จะแก้พร้อม Capture rebuild), `ShadowPlay NEXT.sln` ยังอ้างโปรเจกต์ Capture ที่ปิดแล้ว 11 จุด, GPU event ยังไม่อยู่ใน NodeAPI event whitelist

## เริ่มตรงนี้ — จัดงานให้ดูแลทีละส่วน

**ตรวจขอบเขตจาก Source: 5 พฤศจิกายน 2569 (2026-11-05), `Stable`.** งานที่ 1 แยก NodeAPI ContainerEvents handler แล้วและผ่านชุดตรวจเฉพาะส่วน 37/37 รายการตาม Node test runner; งานที่ 2 แยก simulation dispatch ของ ContainerTestApi ไปยัง [ContainerSimulatedDispatch.cs](NVIDIA%20Container/Components/Diagnostics/ContainerSimulatedDispatch.cs) แล้วและผ่าน route parity 84/84, control request security 13/13 และ hotkey contract 59/59 ตาม dotnet test runner (ตรวจ 2026-11-07); งานที่ 3 ยังรอตรวจงาน Launcher ที่แก้ร่วมกัน; งานที่ 4 เริ่มชิ้นแรก (4a: shared storage + appdata flags) ผ่าน source/build แล้ว (ตรวจ 2026-11-07) — 4b query dispatch กับงานที่ 5 ยังเป็นข้อเสนอ ยังไม่ได้ deploy หรือตรวจ installed runtime จากการ refactor ครั้งนี้

เป้าหมายของการ “Defragment” คือเปิดปัญหาหนึ่งเรื่องแล้วรู้ว่าเริ่มที่ไหน ใครเป็นเจ้าของผลลัพธ์ และตรวจจบได้อย่างไร ใช้แผนที่นี้เป็นทางเข้าหลัก แล้วตามไปยัง README/contract ของแต่ละเจ้าของระบบ

| กลุ่มงาน | ส่วนที่ดูแลแยกกันภายในกลุ่ม | จุดจบของความรับผิดชอบ |
|---|---|---|
| 1. ทางเข้าโปรแกรม | `Launcher.Cef/` — bootstrap, หน้าหลัก, รายการโมดูล, คำสั่งเปิด/ปิดชุดโปรแกรม | ส่งคำสั่งและแสดงสถานะที่ตรวจพบ; สถานะโปรเซสไม่ใช่หลักฐานว่าบันทึกวิดีโอสำเร็จ |
| 2. หน้าจอ Overlay | `NVIDIA NodeAPI/osc/` — UI; `NVIDIA OSC/` — native window, input, CEF และการส่งภาพ Overlay | UI เป็นเจ้าของการนำเสนอ; native Host เป็นเจ้าของหน้าต่างและการแสดงผล แยกงานสองส่วนนี้ออกจากกัน |
| 3. คำสั่งและการประสานงาน | `NVIDIA NodeAPI/` — backend ของ UI; `NVIDIA Container/` — ควบคุมโปรเซส, hotkey, game detection และส่งต่อคำสั่ง | NodeAPI เชื่อม UI; Container ประสาน runtime; NvCapture เป็นเจ้าของสถานะการบันทึก |
| 4. ภาพ Overlay ในเกมและ GPU | `NVIDIA Adapter/OSC Adapter/` + `Duluka Hook/`; `Ansel Adapter/` + `ReShade Ansel/`; `NVIDIA Graphics/` | แต่ละตัวคงเจ้าของและสัญญาของตัวเอง: Hook/rendering, effects และ GPU preferences/observations เป็นคนละงาน |
| 5. การบันทึก | `NVIDIA Capture/` — worker/API; `EngineCapture/Duluka Capture/` — session, source, encoder, audio และ mux | Duluka Session เดียวเป็นเจ้าของเวลาและผลลัพธ์ของการอัด; แยกชิ้นส่วนภายในผ่าน contract |
| 6. การประกอบและตรวจงาน | `NVIDIA Config/`, `../Common/`, `../Scripts/`, build definitions และ tests ของเจ้าของแต่ละส่วน | Config ระบุเจ้าของแต่ละค่า; build/staging ระบุ input/output; tests อยู่กับส่วนที่รับผิดชอบพฤติกรรมนั้น |

นี่เป็น **กลุ่มสำหรับแบ่งงาน** ไม่ใช่ข้อเสนอให้รวมแต่ละกลุ่มเป็นโปรเซสหรือ project เดียว เส้นแบ่งของแต่ละ component ยังต้องชัด แม้อยู่ในกลุ่มเดียวกัน

`Server/` เดิมเป็นระบบบัญชี/Portal อีกขอบเขตหนึ่ง — **แยกออกเป็น repo ของตัวเองแล้ว (2026-11-07, commit 4f06563770)** อยู่ที่ `../../Production - Private/ShadowPlay-NEXT-Server/` (มี `.gitignore` กัน `.server-secret` แล้ว); งานบัญชีและเว็บแยกจากงาน desktop runtime ส่วน `FFmpeg/` เป็น dependency/tooling ที่ต้องระบุผู้ใช้และเวอร์ชัน (ย้ายไป `Close Project/FFmpeg/` แล้ว 2026-11-22); เมื่อเลือก standalone FFmpeg recorder ตัว engine นั้นเป็นเจ้าของ pipeline ของตัวเอง

## โมดูลหลัก

| Path | หน้าที่หลัก |
|---|---|
| `Launcher.Cef/` | Native CEF launcher/bootstrap |
| `Overlay On-Screen Control/NVIDIA OSC/` | Native C++ OSC UI Host และ Desktop Overlay compositor |
| `Overlay On-Screen Control/NVIDIA NodeAPI/osc/` | ตัวหน้า UI HTML/CSS/JavaScript ของ OSC; ส่วนขยายปัจจุบันอยู่ใน `osc/Module/` |
| `Overlay On-Screen Control/NVIDIA NodeAPI/index.js` + `shims/` | จุดประกอบ local backend, ให้บริการหน้า OSC และเชื่อมคำสั่ง/สถานะไปยังเจ้าของ runtime |
| `Overlay On-Screen Control/NVIDIA NodeAPI/NVIDIA Web Helper/` | Host ของ Node/API backend |
| `NVIDIA Container/NVIDIA ShadowPlay Helper/` | Helper/Hotkey component; staged alongside the Container runtime |
| `NVIDIA Adapter/OSC Adapter/` | Managed host ของ OSC Adapter; `Program.cs` เลือก architecture และเส้นทางโหลด native Hook |
| `NVIDIA Adapter/OSC Adapter/Duluka Hook/` | Native Hook ฝั่งเกม, D3D renderers และสัญญา frame transport/ABI |
| `NVIDIA Adapter/Ansel Adapter/` | ชั้น **{Adapter} Ansel** — จุดรวมสัญญาเชื่อมต่อ Hook, ReShade Engine, Named Pipe, NodeAPI และ OSC; ดู `README.md` |
| `NVIDIA Adapter/Ansel Adapter/ReShade Ansel/` | **{Engine}: ReShade Ansel** — D3D11 ReShade runtime, INI presets, shader session, named-pipe server; source/binaries built from this nested engine. Adapter entry point and contract: `NVIDIA Adapter/Ansel Adapter/README.md`. |
| `Close Project/NVIDIA Capture/` | **ย้ายออกแล้ว (2026-11-22)** — จะทำระบบ Capture ใหม่ทั้งระบบ; ของเก่าอยู่ใน archive + git history ที่พาธเดิม `NVIDIA Capture/`; lane ของ Capture ปิดจนกว่าระบบใหม่จะมา |
| `NVIDIA Container/` | Controller/runtime service และ game/runtime integration |
| `NVIDIA Graphics/` | GPU inventory, game profiles และ GPU telemetry/management |
| `NVIDIA Config/` | Config files ที่เป็น input ของ runtime |
| `Close Project/FFmpeg/` | **ย้ายออกแล้ว (2026-11-22)** ตาม Capture — binaries local-only (gitignored); staging path ใน build-dev.ps1 รอแก้พร้อม Capture rebuild |

## เส้นทางเชื่อมที่ต้องรักษา

```mermaid
flowchart LR
    UI[OSC UI] -->|คำสั่งและสถานะ| API[NodeAPI]
    API -->|Capture control| CT[Container]
    CT -->|CaptureWorkerGateway| CAP[NvCapture]
    CAP --> SESSION[Duluka RecordingSession]
    HOST[Native OSC Host] -->|ภาพ Overlay ผ่าน frame contract| HOOK[OSC Adapter / Duluka Hook]
```

ลูกศรแสดงขอบเขตความรับผิดชอบ ไม่ใช่ลำดับเริ่มโปรเซสทั้งหมด เส้นทางส่งภาพ Overlay แยกจากเส้นทางบันทึก ภาพที่ Hook แสดงได้ยังไม่ใช่หลักฐานว่า Capture บันทึกภาพนั้นได้

- **Capture control:** [NodeAPI record commands](Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/shims/capture-record-commands.js) → [Container gateway](NVIDIA%20Container/Components/Runtime/CaptureWorkerGateway.cs) → [worker REST API](NVIDIA%20Capture/src/%5BAPI%5D/CaptureRestApiServer.vb) → [recording host](NVIDIA%20Capture/src/%5BAPI%5D/RecordingEngineHost.vb). แยกการรับคำสั่งออกจากผลการทำงานจริง; worker ติดต่อไม่ได้ต้องคงความไม่แน่นอนของสถานะ
- **Frame transport:** native Host และ Hook ใช้สัญญาภาพร่วมกัน; [D3D11 publisher](Overlay%20On-Screen%20Control/NVIDIA%20OSC/src/OscFramePublisher/OscD3D11FramePublisher/OscD3D11FramePublisher.cpp) อ้างอิง header ของ Hook โดยตรง การแก้สัญญานี้ต้องตรวจทั้งผู้ส่งและผู้รับ
- **Duluka:** ยึด [Session-Centric Recording Contract](../docs/architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md) และ [คำอธิบายภาษาไทย](../docs/architecture/SESSION-CENTRIC-RECORDING-TH.md). Source, encoder, audio และ mux แยกหน้าที่ แต่คง SessionId/clock/timeline/ผลลัพธ์ภายใต้ Session เดียว; OBS/NVIDIA/standalone FFmpeg ยังคง pipeline ของตัวเอง
- **Config:** ใช้ [Config ownership matrix](../docs/CONFIG_OWNERSHIP_MATRIX.md) ระบุผู้เขียนและผู้อ่านค่า; การแยกโค้ดไม่ควรสร้างเจ้าของ config ซ้ำ

## ลำดับ Defragment ที่เสนอ

ลำดับนี้แสดงงานที่ทำแล้วและงานถัดไปจากโค้ดที่ตรวจ แต่ละชิ้นต้องระบุไฟล์ที่แตะ พฤติกรรมเดิม ขอบเขตการเชื่อม และหลักฐานก่อนย้ายไปชิ้นถัดไป

| ลำดับ | งานหนึ่งชิ้น | เกณฑ์จบ |
|---|---|---|
| 1 — Source/tests ผ่าน | แยก handler `/Backend/v.1.0/ContainerEvents` จาก [NodeAPI index.js](../Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/index.js) ไปยัง [container-events-route.js](../PROJECT/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/shims/container-events-route.js) ที่รับ dependency ชัดเจนแล้ว | ส่วนนี้ใน `index.js` เหลือการประกอบ/ลงทะเบียน; handler tests ใหม่ 18/18 และรวม regression เฉพาะส่วน 37/37 ผ่าน; ยังไม่ deploy |
| 2 — Source/tests ผ่าน | แยก simulation/test dispatch ออกจาก production routes ใน [ContainerTestApi.cs](NVIDIA%20Container/Components/Diagnostics/ContainerTestApi.cs) ไปยัง [ContainerSimulatedDispatch.cs](NVIDIA%20Container/Components/Diagnostics/ContainerSimulatedDispatch.cs) แล้ว | host เหลือ transport, security validation, OBS runtime routes และการส่งต่อ gateway/capture/GPU; state machine จำลอง ShadowPlay/NvCamera/Duluka ย้ายพร้อม gate/เครื่องหมายเดิม (menu-support ยังตอบแม้ test mode ปิด); route parity ใหม่ 84/84, security 13/13, hotkey 59/59 ผ่าน และ `NvContainer.csproj` build 0 warning; ยังไม่ deploy |
| 3 | แยกคำสั่งเปิด/ปิด Launcher ที่ [quick-ui.js](Launcher.Cef/ui/quick-ui.js) เรียกผ่านปุ่ม DOM ของ [app.js](Launcher.Cef/ui/app.js) | ทั้งสองหน้าตาเรียก command เดียวกันโดยตรงและส่งหนึ่งคำสั่งต่อการกด; ทำหลังตรวจงาน Launcher ที่กำลังแก้ร่วมกัน |
| 4 — 4a Source/build ผ่าน | แยก shared storage + appdata flags จาก [osc_main.cpp](Overlay%20On-Screen%20Control/NVIDIA%20OSC/src/osc_main.cpp) ไปยัง [osc_shared_storage.cpp](Overlay%20On-Screen%20Control/NVIDIA%20OSC/src/osc_shared_storage.cpp) แล้ว (query dispatch คงอยู่ใน osc_main เป็นงาน 4b) | baseline และ post-extraction native build ผ่าน Release\|x64 ด้วย CEF_ROOT ภายนอก (0 error); ย้าย verbatim 108 บรรทัด, internals เป็น static ใน TU ใหม่, callers ใช้ชื่อเดิมผ่าน header; ยังไม่ deploy และยังไม่ตรวจ live window/CEF จริง |
| 5 | แยก Capture hosting ออกจาก `UI_Engine` ตาม seam ของ `RecordingEngineHost` และ REST API | พฤติกรรม lifecycle/timeout/state เดิมผ่าน fake/offline tests; Session/encoder/audio/mux ownership และ compatibility เดิมคงอยู่ |

**หลักฐานงานแรก:** โค้ดที่เปลี่ยนมี NodeAPI `index.js`, shim ใหม่หนึ่งไฟล์ และ [containerEventsRoute.test.js](../PROJECT/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/tests/containerEventsRoute.test.js). เปรียบเทียบ handler กับโค้ดก่อนแยกแล้วตรงกัน ยกเว้นการส่ง event ผ่าน dependency ที่รับเข้ามา; รักษา shared hotkey state, dispatcher queue และลำดับ middleware เดิม ตรวจ non-loopback, body/event limits, JSON/events ผิดรูปแบบ, validation, native toggle ล้มเหลว/ค้าง และผลสำเร็จบางส่วนด้วยข้อมูลจำลอง ใช้ [containerHotkeyEvent.test.js](../Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/tests/containerHotkeyEvent.test.js) ตรวจ helper รวมถึง timeout/no-retry กับปลายทางที่ชุดทดสอบสร้างเอง ดูคำสั่งตรวจซ้ำใน [NodeAPI README](../Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/README.md)

งานตรวจผ่านระดับ source/tests ต้องรายงานแยกจาก build, deployment และ live verification เสมอ สำหรับ Capture การตรวจเฟรมจริง/MP4 ยังต้องใช้ฉากที่เคลียร์ความเป็นส่วนตัวและขอบเขตทดสอบที่ผู้ใช้อนุญาต

### วิธีคุมงานให้เล็กลง

1. เปิดงาน refactor ที่เปลี่ยนพฤติกรรมร่วมกันครั้งละหนึ่งชิ้น; งานอ่านตรวจหรือ tests ที่ไม่ชนไฟล์กันทำคู่ขนานได้
2. ในทุกงานระบุ: **เจ้าของ — ไฟล์ที่แตะ — สัญญาที่คงเดิม — วิธีตรวจ — สิ่งที่ยังไม่พิสูจน์**
3. แยกการย้ายโค้ดออกจากการเพิ่มฟีเจอร์ เพื่อให้ตรวจได้ว่าพฤติกรรมเดิมยังอยู่ครบ
4. รักษา public routes, assembly/process names, config schema และ runtime paths จนกว่าจะมีงาน migration ของสิ่งนั้นโดยเฉพาะ
5. ใช้ README ของแต่ละโมดูลบอกวิธีทำงานปัจจุบัน; รายงานลงวันที่ใช้เก็บหลักฐานเฉพาะ revision แล้วลิงก์กลับมาที่เจ้าของ แยกความคืบหน้า “มีโค้ด / tests ผ่าน / build ผ่าน / ติดตั้งแล้ว / ตรวจใช้งานจริงแล้ว”

## เส้นทาง Build

- `Project/build.bat` เป็น entry point ที่เรียก `Scripts/build-dev.ps1`.
- `Scripts/build-dev.ps1` คือรายการ Build ของโมดูลที่ใช้งานและขั้นตอน Stage runtime.
- ณ การตรวจ 2026-11-22: script เดินโหมด **CBT1** เป็นหลัก — default destination `Build\Build-DEV\ShadowPlay NEXT [CBT1]` (แตะได้เฉพาะด้วย `-AllowCBT1Stage`), การ stage ไป Production ต้อง `-AllowProductionStage`, config อยู่ `Build\Config-Build\Build-DEV\`; การแยก build ตามทุกกลุ่มงานยังเป็นงานที่ต้องออกแบบ Script นี้มีขั้นตอน staging จึงต้องอ่านผลข้างเคียงและระบุ output ก่อนใช้เป็นการตรวจงาน; **known gap:** ยัง stage FFmpeg จาก `Project\FFmpeg` เดิม (ย้ายไป Close Project แล้ว) — แก้พร้อม Capture rebuild
- Source/Intermediate ของ native OSC ปกติอยู่ใน `Overlay On-Screen Control/NVIDIA OSC/bin/` และ `obj/`.
- Test build แยกของ OSC อยู่ใน `Overlay On-Screen Control/NVIDIA OSC/build_test/NVIDIA OSC_Test/`.
- Runtime ที่ Stage แล้วอยู่ใต้ `Build/NVIDIA ShadowPlay/`; อย่าสับสนกับ Source ใน `Project/`.

## แยกอาการก่อนแก้

- **หน้า UI/Module:** เริ่มจาก `NVIDIA NodeAPI/osc/`; route/backend อยู่ที่ `NVIDIA NodeAPI/index.js` และ `shims/`. ปัญหาการ host/startup ของ Node runtime ให้ตรวจ `NVIDIA Web Helper/`.
- **Desktop overlay / CEF rendering:** `NVIDIA OSC/src/osc_main.cpp` (CEF + Desktop compositor/Present).
- **OSC → Hook frame bridge:** API-oriented layout อยู่ใน `NVIDIA OSC/src/OscFramePublisher/`; D3D9 CPU bridge อยู่ใน `OscD3D9FramePublisher/`, D3D11 shared-texture/readback/worker/metadata อยู่ใน `OscD3D11FramePublisher/`, และ utilities อยู่ใน `Common/`. `OscD3D10FramePublisher/` เป็นโฟลเดอร์เตรียมไว้เท่านั้น เพราะ bridge ปัจจุบันประกาศ consumer API แค่ D3D9/D3D11.
- **เกม Hook / DXGI / D3D9-D3D11:** เริ่มจาก `NVIDIA Adapter/OSC Adapter/Duluka Hook/`.
- **การประกอบ runtime หรือ path ที่ deploy:** ตรวจ `Scripts/build-dev.ps1`, Config และ output ใต้ `Build/NVIDIA ShadowPlay/`.

การเปลี่ยนชื่อหรือย้าย Source ควรแก้ references ใน project/build scripts ให้ครบ แล้ว Build ตรวจสอบก่อนทดสอบ runtime ห้ามถือว่าไฟล์ที่มีชื่อคล้ายกันเป็นเจ้าของระบบเดียวกันโดยยังไม่ตรวจ project configuration
