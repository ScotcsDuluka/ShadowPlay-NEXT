# ShadowPlay NEXT — Project Map ปัจจุบัน

สำรวจบน AORUS-DESKTOP วันที่ 13 ธ.ค. 2026 | ราก: `C:\My Project\NVIDIA-Shadowplay\Production` | Git: `Stable @ 7062712c75`. แผนที่นี้อ้างอิงไฟล์ในเครื่อง ไม่ถือว่า HEAD, โฟลเดอร์ Dev และโปรเซสที่กำลังรันเป็นรุ่นเดียวกัน

## 1. รากและเจ้าของโมดูล

~~~text
Production/
  PROJECT/
    Launcher.Cef/                  Launcher / Bootstrap — เก็บซอร์สเดิม
    NVIDIA Graphics/               GPU Profiles / Contracts — เก็บซอร์สเดิม
    NVIDIA Container/              Container / Services / Hotkey Helper
    Overlay On-Screen Control/
      NVIDIA OSC/                   C++ / CEF 73 Host: paint, queue, Desktop Present
      NVIDIA NodeAPI/               UI/CEF bridge adapter, API, OSC web UI
    NVIDIA Adapter/                 OSC Adapter + Ansel Adapter — แยกจาก Desktop Host
    NVIDIA Config/                  ค่าตั้งต้น/ไฟล์ตั้งค่าฝั่งโปรเจกต์
    Close Project/
      NVIDIA Capture/               ซอร์ส Capture รุ่นที่พักไว้ — ห้ามหยิบมาเป็น active build
      FFmpeg/                       เครื่องมือที่พักไว้พร้อม Capture
  Common/                          ซอร์สที่หลายโมดูลใช้ร่วมกัน
  Scripts/                         build-dev, Shell lane, ตรวจ layout และงานแยก
  tools/BuildTool/                 หน้าควบคุม Build อีกทาง; ยังอ้าง Config รุ่นเก่า
  Build/                           โครง Dev, Test, Preview และ Product ด้านล่าง
  docs/ / Tester/ / devtools/       เอกสาร, เครื่องมือทดสอบ, เครื่องมือพัฒนา
  Local-Only/ / Web Github/         แยกจากชุด Build Windows หลัก
~~~

| โมดูล | จุดเริ่มใน `PROJECT/` | สถานะ/ขอบเขต |
|---|---|---|
| Launcher | `Launcher.Cef/Launcher.vcxproj`, `Launcher Bootstrap.vcxproj`, `ui/` | สร้าง Launcher แบบแยกได้ในรอบก่อนย้าย Config; ไม่ต้องเขียนใหม่ |
| NVIDIA Graphics | `NVIDIA Graphics/NvGraphics.App`, `NvGraphics.Contracts` | แยก GPU preferences กับ graphics contracts; Container อ้างสอง project นี้ |
| Container | `NVIDIA Container/NvContainer.csproj`, `Components/Runtime/CaptureWorkerGateway.cs`, `NVIDIA ShadowPlay Helper/` | เน้น build ให้ครบและตรวจสถานะ/Hotkey ก่อนเปลี่ยนภาษา; ไม่ส่งเฟรมภาพผ่าน Container ตามเส้นทางควบคุมที่ตรวจ |
| OSC Host | `Overlay On-Screen Control/NVIDIA OSC/NVIDIA OSC.vcxproj`, `src/osc_main.cpp` | Host C++/CEF 73; แยกทดสอบ Desktop Present จาก Hook. Test CEF เปล่าบน D: มีหลักฐาน callback แล้ว แต่ยังไม่ใช่ FPS แสดงผล |
| NodeAPI + OSC UI | `Overlay On-Screen Control/NVIDIA NodeAPI/index.js`, `shims/`, `osc/`, `NVIDIA Web Helper/` | Backend-facing UI bridge, web UI, settings and notifications. ไล่ route/status ก่อนเสียบ UI ทีละส่วน |
| Adapter / Ansel | `NVIDIA Adapter/OSC Adapter`, `NVIDIA Adapter/Ansel Adapter` | มีซอร์สแยก; desktop baseline ไม่เริ่มโมดูลนี้ |
| Capture | `Close Project/NVIDIA Capture/`, `Close Project/FFmpeg/` | มี source/archive และ Dev มี `NvCapture.dll` เก่า แต่ไม่มี `PROJECT/NVIDIA Capture/NVIDIA Capture.vbproj` ที่ Build เต็มต้องใช้. แยกเป็น Rebuild lane ของตัวเอง |

## 2. ทางเดินที่ต้องแยกในการทำแผนที่ backend

- Rendering: เว็บ OSC → **CEF native host** → frame callbacks → queue → Desktop Present. FPS / Render Mode ใช้ `cefQuery` เข้า host; ไม่สรุปว่า NodeAPI ถือค่าหรือรับภาพทุกเฟรม ต้องแยกค่าที่เลือก ค่าที่อ่านกลับ และเฟรมที่ส่งจริง
- Recording: OSC/NodeAPI → Container gateway → NvCapture. สถานะจริงไหลกลับจาก worker ไป Notifier. `NodeAPI/index.js:627`, `NvContainer.cs:176,211,894–905` เป็นจุดเริ่มอ่าน ไม่ยืนยันว่าทางนี้ใช้งานสดกับบิลด์ปัจจุบัน
- Hotkey: เริ่มหา owner ที่ `NVIDIA Container/NVIDIA ShadowPlay Helper` แล้วเทียบ binding ที่ตั้งกับ binding ที่ลงทะเบียนจริง อย่าลบของเก่าก่อนรู้ว่าใครเป็นเจ้าของ
- Screenshot / Photo Mode / Game Filter: ไล่ capability → status/route → เวลา tile แสดง แยกกันสามปุ่ม; อาการขึ้นช้าเป็นสมมติฐานที่ต้องตรวจ ไม่ใช่คำยืนยันว่า backend ทั้งชุดเสีย

## 3. แผนที่ Build

| บทบาท | ตำแหน่งจริง |
|---|---|
| Config หลัก | `Build/Build-DEV/Config-Build/Build-DEV/` → `build-paths.json`, `dev-layout.json`, `cbt1.version.props`, `cbt1-cpp.targets`, version template + marker |
| CBT1 Dev ที่มีไฟล์อยู่ | `Build/Build-DEV/ShadowPlay NEXT [CBT1]/` — เห็น Launcher, NvCapture และ NvContainer. ไม่ใช่หลักฐานว่า compile ล่าสุดหรือเปิดแล้วทำงานครบ |
| Test ใน tree | `Build/Build-DEV/TEST-Build/` |
| Layout Preview | `Build/Build-DEV/Config-Build/Build-DEV/Layout-Preview/` — ดูหน้าตาเท่านั้น ไม่เติม DLL ให้ build |
| ข้อมูลอ้างอิงเก่า | `Build/Build-DEV/Null/` และ `.../Config-Build/Build-DEV/Null/` — ไม่ใช่ config ของ runtime |
| Product | `Build/Build-Product/CBT1/` — พบเพียง `.gitkeep`; ยังไม่มี Product package ในตำแหน่งนี้ |
| Product Config | `Build/Build-Product/Config Build/Build-Product/` — แยกจาก Dev |
| Validation นอก tree | `D:\ShadowPlay-NEXT\Build-Validation` — สำเนาทดสอบ Shell, Loader และ Desktop Host ไม่ใช่ของติดตั้ง |

ตรวจด้วย `Scripts/Test-CBT1Layout.ps1`: **16 roles ผ่าน, version 4.10.1001.1, ไม่มีการ Build**. Shell เคยผ่าน 5 ตัวและ Launcher tests 57/57 บน D: ก่อนย้าย Config ครั้งนี้ **ห้ามนำผลนั้นมาอ้างว่า Build จาก layout ล่าสุดผ่าน**.

## 4. จุดชนที่ยังต้องแก้ ก่อนจัด PROJECT ใหม่

1. `Scripts/build-dev.ps1:136,530`, `Scripts/Build-CBT1Shell.ps1:35`, `Directory.Build.props:59–60` ยังมีการอ้าง `Build/Config-Build/Build-DEV` ซึ่งไม่ใช่พาธปัจจุบัน. ตรวจ native imports ใน `Launcher.vcxproj:121`, `Launcher Bootstrap.vcxproj:95` และ `NVIDIA OSC.vcxproj:75` ด้วย.
2. `tools/BuildTool/Bridge.cs:53` ยังชี้ `Build/Build-Config`. เช็ก BuildTool แยกก่อนประกาศว่าหน้า Build ใช้แผนที่เดียวกัน.
3. `PROJECT/ShadowPlay NEXT.sln` มี 11 project declarations ที่ตรงกับ `NVIDIA Capture` หรือ `EngineCapture`. Verify/แยกจาก active solution ก่อน full rebuild; ไม่เปลี่ยนให้ชี้ archive.

ลำดับที่แนะนำ: **ต่อสคริปต์ Build + MSBuild stamp เข้ากับ config หลัก → รัน Shell แบบ clean บน D: → ตรวจ artifact และ version → ค่อย map backend Overlay และแยก Capture**. ไม่ย้ายโฟลเดอร์ เปิดโปรแกรม Build หรือ deploy ในงานสำรวจครั้งนี้.

