<!-- SHADOWPLAY NEXT | Flagship ReBuild | Thai edition -->
<div align="center">

# SHADOWPLAY NEXT

**ภาษา:** [English](README.md) · **ไทย**

### FLAGSHIP BUILD. **FLAGSHIP REBUILD.**

**หน้าตาที่คุณคุ้นเคย กับความเป็นไปได้ที่ยังไม่เคยเห็น**

โปรเจกต์ Overlay และระบบบันทึกเกมบน Windows ที่กำลังสร้างสถาปัตยกรรมใหม่อย่างจริงจัง

[![Status](https://img.shields.io/badge/STATUS-ACTIVE_REBUILD-76B900?style=for-the-badge&labelColor=111111)](https://github.com/ScotcsDuluka/ShadowPlay-NEXT/commits/Stable)
[![Last public commit](https://img.shields.io/github/last-commit/ScotcsDuluka/ShadowPlay-NEXT/Stable?style=for-the-badge&labelColor=111111&color=76B900&label=LAST_PUBLIC_COMMIT)](https://github.com/ScotcsDuluka/ShadowPlay-NEXT/commits/Stable)
[![Development](https://img.shields.io/badge/CHANNEL-CBT1_PREPARATION-20252A?style=for-the-badge&labelColor=111111)](#แผนการเปิดตัว)
[![Open Beta](https://img.shields.io/badge/OPEN_BETA-01.01.2027-76B900?style=for-the-badge&labelColor=111111)](#แผนการเปิดตัว)
[![Platform](https://img.shields.io/badge/PLATFORM-WINDOWS_x64-343A40?style=for-the-badge&labelColor=111111)](#ความต้องการของระบบและความเข้ากันได้)

**[เว็บไซต์โปรเจกต์](https://scotcsduluka.github.io/ShadowPlay-NEXT/)** ·
**[ประวัติการพัฒนา](https://github.com/ScotcsDuluka/ShadowPlay-NEXT/commits/Stable)** ·
**[รายงานปัญหา](https://github.com/ScotcsDuluka/ShadowPlay-NEXT/issues)** ·
**[Discord](https://discord.gg/v5qUGVD3jZ)**

</div>

## ศูนย์รวมเอกสารและแผนผังแอป

เริ่มจากจุดเหล่านี้เพื่อดูภาพรวมและหาเอกสารของแต่ละระบบ:

- [แผนผังโครงสร้างแอป](docs/APP-STRUCTURE.md) — ขอบเขตเจ้าของระบบและเส้นทางการทำงานหลัก
- [ดัชนีเอกสาร](docs/README.md) — ทางเข้าคู่มือ สัญญาสถาปัตยกรรม และเอกสารอ้างอิง
- [Project Map](Project/PROJECT-MAP.md) — จุดเริ่มดู source ภายใต้ `Project/`
- [Session-Centric Recording Contract](docs/architecture/SESSION-CENTRIC-RECORDING-TH.md) — สัญญาหลักของ Duluka Capture

> **Architecture หลัก (อนุมัติแล้ว):** [อธิบายฉบับภาษาไทย](docs/architecture/SESSION-CENTRIC-RECORDING-TH.md) · [Canonical Contract ภาษาอังกฤษ](docs/architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md) — Duluka ใช้ Recording Session เดียว เลือก Desktop Capture API, Fullscreen Exclusive Capture API และ Encoder แยกกันได้ โดยมี Audio Timeline และ MP4 Mux เดียว ฟีเจอร์ที่ยังไม่พัฒนาจะระบุสถานะตามจริง

> [!IMPORTANT]
> **สองยุคของโปรเจกต์ วิสัยทัศน์เดียวกัน**
>
> **NVIDIA ShadowPlay OBT3** คือรุ่นเดิมที่เผยแพร่แล้ว ส่วน **ShadowPlay NEXT** คือโปรเจกต์ยุคใหม่ที่อยู่ระหว่างการ ReBuild อย่างหนัก **CBT1 ยังไม่เปิดเผยแพร่ต่อสาธารณะ** และ **OBT1 ตั้งเป้าเปิดวันที่ 1 มกราคม 2570 (2027)** วันที่ดังกล่าวเป็นเป้าหมาย ไม่ใช่การรับประกันว่าจะเปิดได้ตามกำหนด
>
> **โครงการอิสระ ไม่ใช่ผลิตภัณฑ์อย่างเป็นทางการของ NVIDIA** ไม่มีความเกี่ยวข้อง การสนับสนุน หรือการรับรองจาก NVIDIA Corporation เครื่องหมายการค้าของ NVIDIA, GeForce และ ShadowPlay เป็นของเจ้าของสิทธิ์ที่เกี่ยวข้อง อ่านเพิ่มที่ [สิทธิ์และที่มาของซอฟต์แวร์](#สิทธิ์และที่มาของซอฟต์แวร์)

---

## นี่ไม่ใช่แค่การอัปเดตธรรมดา

จุดเริ่มต้นของโปรเจกต์คือการสร้างประสบการณ์ ShadowPlay ผ่าน **VB.NET / Windows Forms** พร้อมระบบหน้าตาโปรแกรมและการบันทึกภาพที่พัฒนาขึ้นเอง

แต่ **NEXT** ไปไกลกว่านั้น ทั้งการเชื่อมต่อ **OSC บน CEF**, **Native Host**, ระบบ UI Mods, การทดลอง **Renderer / Hook**, การพัฒนา Capture Engine, บริการตรวจจับเกม และสถาปัตยกรรมที่ทำงานร่วมกันผ่านหลายโปรเซส

รูปลักษณ์แบบ NVIDIA ที่คุ้นเคยยังคงอยู่ ขณะที่ระบบเบื้องหลังถูกพัฒนาใหม่อย่างรวดเร็ว

> **OBT3 คือ Flagship Build ส่วน NEXT คือ Flagship ReBuild**
>
> *ความเร็วของการพัฒนาบางช่วงนำหน้า Changelog ไปแล้ว README นี้จึงเป็นภาพรวมของงานที่ตรวจสอบได้ ไม่ใช่คำยืนยันว่าโค้ดทุกส่วนในเครื่องนักพัฒนาถูก Push หรือเผยแพร่เป็นตัวติดตั้งแล้ว*

### โปรเจกต์เดียว สองยุค

| หัวข้อ | NVIDIA ShadowPlay — OBT3 | ShadowPlay NEXT — CBT1 / OBT1 |
|---|---|---|
| ยุคของโปรเจกต์ | Flagship รุ่นเดิม | แพลตฟอร์มยุคใหม่ที่กำลัง ReBuild |
| UI | Overlay จาก VB.NET / WinForms | ทรัพยากร OSC สไตล์ NVIDIA บน CEF / Angular พร้อม Mods ของโปรเจกต์ |
| สถาปัตยกรรม | ระบบ Desktop และ Recording รุ่นเดิม | Native OSC Host, NodeAPI, Container, Adapter, Graphics, Capture และ Launcher |
| การปรับแต่ง | ชุด Controls รุ่นเดิม | Freestyle V5, Native Menu และระบบเชื่อมต่อโปรไฟล์เกม |
| สถานะ | **เปิดให้ใช้ OBT3 แล้ว** | **เตรียม CBT1** และ **ตั้งเป้า OBT1 วันที่ 01.01.2027** |
| ดาวน์โหลด | [รุ่น OBT3](https://github.com/ScotcsDuluka/NVIDIA-Shadowplay/releases/tag/Release-OBT-3) | **ยังไม่ประกาศตัวติดตั้ง CBT1 แบบสาธารณะ** |

<details>
<summary><b>ชมภาพ Overlay รุ่นเดิม</b> — เป็นภาพ Legacy ไม่ใช่ภาพ ShadowPlay NEXT</summary>

<br>

หน้าตา Legacy เป็นส่วนหนึ่งของประวัติโปรเจกต์ แต่ไฟล์ภาพ Screenshot ไม่อยู่ใน Snapshot ของ Repository นี้ จึงไม่ใช้ภาพ Legacy เป็นหลักฐานว่ารุ่น NEXT ถูกเผยแพร่แล้ว

</details>

## แผนการเปิดตัว

| ระยะ | ผู้เข้าถึง | จุดประสงค์ | สถานะ |
|---|---|---|---|
| **NVIDIA ShadowPlay OBT3** | ผู้ใช้ทั่วไป | Flagship รุ่นเดิม | **เปิดให้ใช้งานแล้ว** |
| **ShadowPlay NEXT CBT1** | ตามนโยบายของ Account/Tester Server | ระบบอยู่อีก Repository และต้องตรวจสถานะจากเจ้าของ Server | **Repository นี้ยืนยันสถานะการเปิดรับปัจจุบันไม่ได้** |
| **ShadowPlay NEXT OBT1** | ตั้งใจเปิดให้ผู้ใช้ทั่วไปทดสอบ | Open Beta รุ่นแรกของ NEXT | **เป้าหมาย: 1 ม.ค. 2570** |
| **ShadowPlay NEXT 1.0** | ผู้ใช้ทั่วไปเมื่อระบบพร้อม | รุ่นที่ผ่านเกณฑ์เสถียรภาพและความเข้ากันได้ | **ยังไม่กำหนดวัน** |

**CBT1 ต้องเน้นหลักฐานการทำงานจริง ไม่ใช่แค่ความตื่นเต้นจาก Trailer** โดยเฉพาะวงจรเปิด/ปิด Overlay, การส่ง Input, ความสมบูรณ์ของไฟล์วิดีโอ, ความเข้ากันได้ของ GPU/Adapter และพฤติกรรมที่แตกต่างกันตามเกม

**CBT1 Invite-only และการสมัครทั่วไปเป็นคนละสถานะ:** ระบบ Account/Tester Server ย้ายไปอยู่ Repository แยกแล้ว; Repository Desktop นี้ไม่มีการตั้งค่า Rollout ปัจจุบันของ Server ข้อมูล Invite/Registration ในรายงานเก่าต้องตรวจยืนยันกับผู้ดูแล Server ก่อนใช้อ้างเป็นสถานะปัจจุบัน และไม่ได้หมายความว่ามีตัวติดตั้ง CBT1 เปิดให้ดาวน์โหลดแล้ว

**บัญชีผู้ใช้ไม่ใช่การสมัคร CBT1:** Source ของ Launcher มีปุ่ม **Account** เพื่อเปิด Duluka Account Portal ในเบราว์เซอร์ภายนอก (ไม่ใช่ฟอร์ม Login ภายใน CEF Launcher) นโยบายสมัครบัญชี การรับสมัคร CBT1 และการตรวจ Login ครบวงจรเป็นความรับผิดชอบของ Server Repository แยก จึงยืนยันจาก Source Desktop นี้ไม่ได้ ดู [Launcher](Project/Launcher.Cef/README.md)

---

## กำลังสร้างอะไรอยู่บ้าง?

**คำอธิบายสถานะ:** `พัฒนาแล้ว / อยู่ระหว่างทดสอบ` หมายถึงมีโค้ดและผลทดสอบเฉพาะบางส่วน **ไม่เท่ากับเปิดให้ใช้งานจริงกับทุกเกม**; `ทดลอง` หมายถึงยังขาดการยืนยันในสถานการณ์จริง; `วางแผน` ไม่ได้หมายความว่าใช้งานได้แล้ว

| ระบบ | สิ่งที่มีหรือกำลังเชื่อมต่อ | สถานะด้านวิศวกรรม |
|---|---|---|
| **OSC / Native Host** | หน้าตา CEF + Angular, เชื่อม Native Host, NVIDIA Controls และวงจร Route/Input | **พัฒนาแล้ว / กำลังทดสอบ** |
| **Freestyle V5** | ลากจัด Main-menu, Group/Control, Block แบบ Small / Side / Big, Auto-Fill, Undo / Done / Cancel พร้อม `md-menu` และ `md-select` จริง | **พัฒนาแล้ว / กำลังทดสอบ** |
| **OSC Motion** | Transition, การจัดตำแหน่งล่วงหน้า และการทำงานร่วมกับวงจร Native OSC | **พัฒนาแล้ว / ยังตรวจ Open-Close** |
| **Game Profiles / GPU Preferences** | จัดการโปรไฟล์รายแอปจากไฟล์ `.exe`, ตั้งชื่อ, เลือก GPU Adapter และกำหนด Windows Graphics Preferences ผ่าน NVIDIA Graphics Backend พร้อม Control เสริมใน Freestyle V5 | **ผู้พัฒนาทดสอบบนโน้ตบุ๊กจริง: พบ GPU แยกกัน เลือกการ์ดได้ เกมเรนเดอร์ผ่าน GPU ที่เลือกจริง และค่าที่บันทึกยังอยู่หลัง Restart** |
| **ApplicationOntology / ฐานข้อมูลเกม** | แค็ตตาล็อก Game Identity แยกที่ `C:\\My Project\\nv-ontology-pages` มีข้อมูลเกม ชื่อ `.exe` คำใบ้ Graphics API และการแจ้งอัปเดต | **แค็ตตาล็อกในเครื่อง v1.2.9 / 23 รายการ (24 ต.ค. 2569); ยังไม่ยืนยันว่า Public API อัปเดตแล้ว; การจับคู่ชื่อไฟล์ไม่ใช่ SHA-256 Identity** |
| **Game Filter / ReShade Manager** | OSC Settings มีหน้าตรวจ ReShade ในโฟลเดอร์เกม, คำใบ้ Graphics API และเปิดเว็บ Setup ทางการโดยให้ผู้ใช้ยืนยันก่อน | **มี Info/Inspect API และ Guard ฝั่ง JS พร้อมผลทดสอบเฉพาะส่วน แต่ไม่มีคำสั่งติดตั้ง/ถอน DLL จาก NodeAPI; ยังไม่ยืนยันการคลิกจริงใน CEF และ Effect ในเกม** |
| **DirectX Adapter / Hook** | มีโค้ด Native D3D9/D3D9Ex และ D3D11 พร้อมชุดทดสอบ DX9Ex GPU-to-GPU IPC ข้ามโปรเซสและ x86/x64 | **ทดลองอยู่; ยังไม่รับรอง Auto-Hook เกมจริง อัตราเฟรม หรือความเข้ากันได้ทุกเกม** |
| **NVIDIA Capture** | Capture และ Encoder, ตรวจจอด้วย DXGI, เลือกจอ, Screenshot Engine และ Container Relay | **มีโค้ดและผลทดสอบเฉพาะส่วน; ยังไม่รับรอง Record/Replay และ UI End-to-End Runtime** |
| **Encoder & Audio** | Native NVENC กับ FFmpeg หลายโหมด, WASAPI, Timing, Mux และ Integrity Checks | **ความพร้อมแตกต่างกันตาม Engine** |
| **NVIDIA Container / Config** | ควบคุมโปรเซส, GameWatcher, Capture Relay, ตรวจคำขอและประสานโมดูล | **กำลังทดสอบ; Source, Staged Build และ Runtime ที่รันอยู่อาจไม่ตรงกัน** |
| **Launcher / Modules** | หน้าแบบง่าย เปิด/ปิด ShadowPlay และแสดง Core Modules 11 รายการพร้อมสถานะ Runtime แบบอ่านอย่างเดียว; หน้า Add-ons ยังไม่มีโมดูลเสริม | **กำลังพัฒนา: Core ห้ามแก้ไข/ปิด/ถอนแยกจากชุดหลัก; ระบบข้อมูลจาก Server ยังเป็นสัญญาเสนอ ไม่ได้เชื่อมจริง; เครื่องมือ Appearance เก่าไม่ถูกโหลดในหน้า Core แบบใหม่** |
| **Gallery / Media** | NodeAPI Recent, CopyFile, Metadata และ MSE/Seek Bridge | **ชุดทดสอบ Backend ผ่าน แต่ยังไม่ยืนยัน Play/Seek ใน CEF จริง; Delete ตอบ 501** |
| **Duluka Account / Tester Portal** | Account Server แยกสำหรับ Username/Password, Session, จัดการอุปกรณ์ และ Portal ผ่านเบราว์เซอร์ พร้อมปุ่ม Account ใน Launcher | **มีโค้ดและผลทดสอบเฉพาะส่วน; Portal บัญชีจริงปิดสมัครบัญชีใหม่และ CBT1 ทั่วไป แต่เปิดขั้นตอนขอสมัครด้วยรหัสเชิญสำหรับบัญชีเดิมภายใต้ Gate แยก; ยังไม่รับรอง Login ภายนอกครบวงจร** |

**อัปเดต Hook Transport และ Capture UI ตาม Source (24 ต.ค. 2569):** D3D9 มี GPU Preview **เฉพาะ Windowed DWM/DirectComposition** พร้อม CPU Fallback ส่วน **D3D9Ex ยังไม่เปิด GPU ให้เลือกใน Production Transport Policy** แม้มีผลทดสอบ Mailbox ข้ามโปรเซส D3D11 มีทางเลือก GPU แต่ D3D10/D3D12/Vulkan/OpenGL ยังไม่มี Native Renderer ที่พร้อมใช้งาน หน้า **Capture Pipeline Design** ล็อกขนาด UI แล้ว แต่เป็นเพียง Preview **ยังไม่บันทึกค่าหรือเชื่อม Encoder จริง** ดู [OSC Host](Project/Overlay%20On-Screen%20Control/NVIDIA%20OSC/README.md) และ [เอกสาร Pipeline UI](docs/UI-CAPTURE-PIPELINE-SIZE-LOCK-20261024.md)

**สองระบบนี้ไม่ใช่สิ่งเดียวกัน:** Game Profiles ใน OSC ใช้จัดการค่าการเลือก GPU รายแอปผ่านบริการ NVIDIA Graphics ในเครื่อง ส่วน ApplicationOntology เป็นระบบแค็ตตาล็อกและการระบุเกม/แจ้งอัปเดต **ไม่ได้เก็บหรือ Apply โปรไฟล์ GPU ของผู้ใช้** ดู [nv-ontology.pages.dev](https://nv-ontology.pages.dev/) และ [ซอร์ส ApplicationOntology-API](https://github.com/ScotcsDuluka/ApplicationOntology-API) โดยการแก้ข้อมูลใน Repository บนเครื่องไม่ได้หมายความว่า Deploy ขึ้นเว็บแล้ว

การเห็นปุ่มบนหน้าจอ **ไม่ได้แปลว่าระบบเบื้องหลังพร้อมใช้แล้ว** เช่น การตรวจพบ DirectX Module ไม่ใช่หลักฐานว่า Hook รองรับเกมนั้น และการแสดงปุ่มอัดวิดีโอก็ไม่ใช่หลักฐานว่าไฟล์ที่ได้สมบูรณ์

### Freestyle V5 — จัด Main-menu ในแบบของคุณ

- แบ่งตำแหน่ง **Group** ได้ทั้งด้านซ้าย กลาง และขวา
- สามารถเพิ่ม **Game Profiles Control** ของ NEXT นอกเหนือจาก Controls NVIDIA เดิม 12 ตัว โดยการเข้าใช้และสถานะจริงขึ้นกับ NVIDIA Graphics Backend ในเครื่อง
- เลือก **Big / Side / Small Block** และรูปแบบ Slot
- ลากสลับ ย้าย และเพิ่ม Controls โดยไม่โคลน NVIDIA Menu Nodes ต้นฉบับ
- รักษา **Settings Control เพียงตำแหน่งเดียว** และตรวจสอบเงื่อนไข Layout
- ทดลองแก้ไขด้วย **Undo / Done / Cancel** โดยไม่บันทึก Draft จนกว่าจะยืนยัน
- รองรับ OSC Motion, รูปแบบ Native Control และการเปลี่ยนภาษา

**หลักฐานวันที่ 23 ตุลาคม 2569:** ชุดทดสอบ Node ที่เลือกสำหรับ V5 ผ่าน **135 / 135** และการทดสอบ Interaction/Viewport/Lifecycle บน CEF จริงในรอบก่อนหน้าผ่าน **18 / 18** **แต่หลังจากนั้น Source เพิ่ม Game Profiles เป็น Control เสริมตัวที่ 13 (จากเดิม 12 ตัวของ NVIDIA) ผลทดสอบเก่าจึงยังไม่รับรองฟีเจอร์ที่เพิ่มใหม่** อย่างไรก็ตาม การทดสอบ Source Preview ครั้งถัดมาผ่านเฉพาะสถานะ Closed/Idle แต่ **ยังไม่ผ่านเกณฑ์ Native Host เปิด Overlay จริง** ตัวเลขนี้เป็นผลเฉพาะเวอร์ชันและขอบเขตที่ทดสอบ ไม่ใช่การรับรอง Release ทั้งชุด

อ่านรายงาน: [Freestyle V5 QA](Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/tools/FREESTYLE-V5-RELEASE-QA-20261023.md) · [CEF RAF / Native Host Audit](Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/tools/FREESTYLE-V5-CEF-RAF-AUDIT-20261023.md)

---

## สรุปสถานะวิศวกรรม — 24 ตุลาคม 2569

ตารางนี้เป็น **สถานะการพัฒนาตามหลักฐานที่บันทึกไว้** ไม่ใช่การรับรองว่าระบบทุกส่วนผ่านเกมจริงหรือมีตัวติดตั้ง ShadowPlay NEXT เปิดให้ดาวน์โหลดแล้ว

| ระบบ | หลักฐานที่ตรวจพบ | สิ่งที่ยังต้องตรวจ |
|---|---|---|
| **Launcher / Core แบบอ่านอย่างเดียว** | Quick UI ปัจจุบันมีสวิตช์ ShadowPlay, Core 11 โมดูลแสดงสถานะในเครื่อง และ Add-ons ที่ยังว่างอยู่; เครื่องมือ Appearance เก่ายังอยู่ใน Source แต่ไม่ได้เปิดใน Core UI | Core ไม่ให้ผู้ใช้แก้ Config/Layout/Background หรือเปิดปิด/ถอนทีละโมดูล ข้อมูล Core จาก Server ยังไม่เชื่อม API จริง และ CEF 73 ยังต้องตรวจความปลอดภัย |
| **Game Profiles / Windows GPU** | Backend กำหนด GPU รายแอปได้; ผู้พัฒนารายงานว่าทดสอบโน้ตบุ๊กหลาย GPU แล้ว เกมเรนเดอร์ผ่านการ์ดที่เลือกจริง และค่าคงอยู่หลัง Restart | ยังไม่ยืนยันทุก Windows/Driver/เกม และ UI ยังไม่ได้โคลน Windows Graphics Settings ครบทุกความสามารถ |
| **ApplicationOntology** | แค็ตตาล็อกในเครื่อง `C:\My Project\nv-ontology-pages\public\catalog.json` ระบุ **v1.2.9 / 23 รายการ** เมื่ออ่านวันที่ 24 ต.ค. 2569; Container ใช้แคชแค็ตตาล็อกที่ผ่านการตรวจข้อมูล | **ยังไม่ได้ตรวจว่ารุ่นนี้ Deploy ขึ้น Public API แล้ว**; ชื่อ `.exe` ตรงกันไม่ได้พิสูจน์ตัวตนเกมด้วย SHA-256 |
| **OSC Adapter / Duluka Hook** | มีโค้ด Native D3D9/D3D9Ex และ D3D11; ผลทดสอบแบบแยกโปรเซสใช้ **Host DX9Ex ตัวจริงส่งให้ Hook Receiver** ผ่าน GPU Shared Texture และเส้นทาง x64→x86 โดยไม่ต้อง Readback CPU ระหว่างการ CopyResource | DX9Ex Mailbox ยังเป็นการทดลอง ต้องตรวจ Hook เกมจริง อัตราเฟรม/FPS การเปิดปิด Overlay และการกลับมาทำงานเมื่อ Focus เปลี่ยน |
| **Capture / Container Relay** | มี DXGI เลือกจอ, Screenshot และ API Relay ใน Source; Container ส่งต่อคำสั่ง ไม่จับภาพเอง; Relay Mock Tests บันทึกผลผ่าน **26/26** | Write API ปิดโดยค่าเริ่มต้น ต้องตรวจ NvCapture Runtime, OSC UI, การบันทึกจริงและไฟล์ภาพที่ได้; Replay ในสัญญาปัจจุบันตอบ **501** |
| **NodeAPI Gallery** | แก้ Recent ให้ค้นโฟลเดอร์ย่อย, CopyFile ตรวจสำเร็จจริง และเพิ่ม MSE Video/Seek Bridge ที่เสิร์ฟหน้า OSC; ชุดทดสอบเฉพาะส่วนผ่าน **58/58** | ยังต้องทดสอบเล่นวิดีโอ Seek และ A/V Sync ใน CEF จริง; คำสั่ง Delete ตั้งใจตอบ **501** ไม่แสร้งว่าลบสำเร็จ |
| **Container / NodeAPI Security** | มี Browser/Loopback Guards, ตรวจ Path ของโปรเซส, นโยบาย Game Identity ด้วย SHA-256 และงาน Pairing Secret พร้อมชุดทดสอบเฉพาะส่วน | ตรวจ Host/Origin ช่วยลดความเสี่ยงจากเว็บ แต่ไม่ใช่การยืนยันตัวตนของทุก Local Process; ต้องตรวจ Policy หลัง Deploy จริง |
| **Ansel / ReShade** | แยก Ansel Adapter จาก ReShade Ansel Engine และมีสัญญา Named Pipe / Game Filter UI | ปุ่ม Game Filter แสดงได้ ไม่ได้แปลว่า Effect หรือ Shader ทำงานในเกมจริง |
| **Duluka Account / Portal** | Source ของ Launcher มีปุ่ม Account ที่เปิด Portal HTTPS ในเบราว์เซอร์ภายนอก; Server มี Login บัญชีเดิม หน้า Account/Devices และเปลี่ยนรหัสผ่าน พร้อมชุดทดสอบแยก | Portal บัญชีหลักยังปิดสมัครบัญชีใหม่และ CBT1 ทั่วไป แต่มีขั้นตอนสมัครแบบ Invite-only สำหรับบัญชีเดิม; ยังไม่ผ่าน Login ภายนอกแบบเต็มวงจร และ **Server Core Catalog** ยังเป็นแผน ไม่ได้เชื่อมจริง |

**เส้นทางเจ้าของระบบ:** `NVIDIA Capture → NVIDIA Container → NVIDIA NodeAPI → OSC UI` สำหรับสถานะและคำสั่ง Capture ส่วน `NVIDIA OSC Host → OSC Adapter / Duluka Hook` เป็นเส้นทาง Overlay Transport ที่ยังทดลองอยู่ โดย NvCapture เป็นผู้เลือกจอและสร้าง Screenshot จริง

**อย่าสับสน:** แก้ Source → Test → Build → Deploy/Restart → ตรวจ Runtime → ออก Public Release เป็นคนละขั้นตอนกัน การแก้ README อย่างเดียวไม่จำเป็นต้อง Restart Engine

อ่านหลักฐานเพิ่มเติม: [Launcher](Project/Launcher.Cef/README.md) · [OSC Adapter](Project/NVIDIA%20Adapter/OSC%20Adapter/README.md) · [DX9Ex GPU Test](Project/Overlay%20On-Screen%20Control/NVIDIA%20OSC/HOST-DX9EX-IPC-DIRECT-GPU-20261024.md) · [Capture Relay](Project/NVIDIA%20Container/CAPTURE-DISPLAY-RELAY-CONTRACT-20261024.md) · [Gallery](Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/NODEAPI-GALLERY-PLAYER-SEEK-20261024.md) · [Security](Project/NVIDIA%20Container/SECURITY-STABILITY-20261024.md)

---

**เอกสารทุกโมดูล:** [แผนผังแอป](docs/APP-STRUCTURE.md) · [ดัชนีเอกสาร](docs/README.md) · [บัญชี README และผลตรวจลิงก์ (13 พ.ย. 2569)](docs/README-COVERAGE-20261024.md)

## สถานะ Intel Capture บน HUAWEI-MateBook — 25 ตุลาคม 2569

ข้อมูลส่วนนี้มาจาก **Branch `intel/duluka-capture` บน HUAWEI-MateBook** เท่านั้น ไม่ใช่การยืนยันว่า `Stable` บน AORUS หรือ Runtime ที่เผยแพร่ใช้ฟีเจอร์เดียวกันแล้ว สถาปัตยกรรมหลักยังยึด [Session-Centric Recording Contract](docs/architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md): **หนึ่ง Duluka RecordingSession** ดูแล SessionId, Clock, Audio Plan, Encoder, Packet Sink และ MP4 Mux โดยแยก Capture API ออกจาก Encoder

| ขั้นตอน | หลักฐานที่ตรวจพบ | ข้อจำกัด |
|---|---|---|
| **I1** | ตรวจ Intel UHD 8086:9B41 และตัวตนจอ/GPU จาก DXGI/CCD พร้อมนโยบายเลือกอุปกรณ์ | การอ่านข้อมูลจอไม่เท่ากับการบันทึกพิกเซลจริง |
| **I2** | เฟรม NV12 สังเคราะห์ → Intel QSV H.264 → RecordingSession เดิม → MP4 ที่ Full Decode ผ่านแบบ VBR/CQP | CBR ยังไม่ผ่านและถูกปฏิเสธ |
| **I3 Transport** | BGRA D3D11 จาก Texture ทดสอบ → CPU Staging → NV12 → Session/QSV/Mux เดิม; **ผ่าน 1,453 / ล้มเหลว 0 / ข้าม 33** ตามรายงาน I3 | ยังไม่ใช่ Live Desktop Capture และไม่ได้พิสูจน์ Audio/A-V Sync |
| **I3 Frame Adapter** | เพิ่ม `BgraFrameAdapter` รับ Frame Wrapper แบบ Borrow โดยตรวจ LUID, Device, Display, Generation และ COM Ownership; รายงานรอบสุดท้าย **ผ่าน 1,725 / ล้มเหลว 0 / ข้าม 33** จาก 6 ขั้น | **ยังไม่เชื่อม Default Desktop Factory** และ Gate `intel_native_live_input_not_verified` ยังอยู่; ชุดล่าสุดไม่รัน 13 การทดสอบ Synthetic Audio เดิม |

**ห้ามสับสน:** Synthetic QSV สำเร็จ **ไม่ได้แปลว่าอัด Desktop/Game จริงได้แล้ว** และข้อมูลของ MateBook ไม่ใช่สถานะ NVENC บน AORUS เครื่องอื่น ดู [NVIDIA Capture คู่มือบน MateBook](Project/NVIDIA%20Capture/README.md) · [รายงาน I3 Adapter](docs/reports/intel-duluka-i3-composition-2026-10-25/README.md) · [รายงาน I3 Transport](docs/reports/intel-duluka-i3-2026-10-25/README.md)

---

**ดัชนีเอกสาร MateBook:** [คู่มือ Capture ของ Branch Intel](Project/NVIDIA%20Capture/README.md) · [รายการ README ที่ตรวจบน MateBook](docs/README-COVERAGE-MATEBOOK-20261025.md) โดยแยกเอกสาร Third-party libvpl ออกจากเอกสารของโปรเจกต์ และไม่อ้างว่าได้ Build/Deploy ระบบใหม่ในงานแก้เอกสารนี้

### อัปเดต Intel I3-B / I3-C — 25 ตุลาคม 2569

ตัวเลข I3 ในตารางด้านบนเป็น **หลักฐานตามช่วงเวลาเดิม** ไม่ใช่ผลล่าสุด: Branch `intel/duluka-capture` บน MateBook มีผล **I3-B แบบ Synthetic ผ่าน 2,056 / ล้มเหลว 0 / ข้าม 33** และงาน I3-C ต่อเนื่องที่ Agent C ทดสอบแยกโดยได้ **ผ่าน 1,938 / ล้มเหลว 0 / ข้าม 0** ในขอบเขต Synthetic โดยเป็นเพียง **คำแนะนำให้รับงานของ Agent C ยังไม่ใช่อนุมัติจาก Main**

ระบบ QSV บน MateBook มี Private ABI **3** และผลตรวจ Color Metadata BT.709 Limited/Full สำหรับไฟล์ Synthetic ที่ทดสอบแล้ว แต่ **B1 Worker Lifecycle ยังมีประเด็น State Race ที่ต้องตรวจ และ B2–B8 ยังไม่ปิด**; ส่วน `intel_native_live_input_not_verified` ยังคงล็อก Live Desktop Capture ไว้ ไม่เกี่ยวกับการ Deploy NVENC บน AORUS ดู [Capture MateBook](Project/NVIDIA%20Capture/README.md) และ [สถานะสอง Worktree](docs/WORKTREE-STATUS-20261025.md)

### AORUS historical source notes (2026-10-25)

## อัปเดตสถานะวิศวกรรม — 25 ตุลาคม 2569

ข้อมูลต่อไปนี้เป็น **หลักฐานใหม่กว่าตารางสถานะ 24 ตุลาคมด้านบน** โดยต้องแยก **Source / Build / Runtime / CEF จริง / FPS เกมจริง** ออกจากกัน

| ระบบ | หลักฐานล่าสุด | สิ่งที่ยังไม่ผ่าน |
|---|---|---|
| **D3D9 Hook เกมจริง** | เห็นภาพ Overlay ผ่านเส้นทาง **Windowed GPU DWM/DirectComposition** ในเกม *Floating Point* x86 แล้ว และ Native Fixture ผ่าน ส่วนโค้ดลดงานบนเฟรม D3D9 CPU ว่างเป็นเพียง **Candidate ทดสอบผ่าน ยังไม่ได้ Deploy** | ยังไม่รับรอง Hook Mode 60 FPS นิ่ง ๆ; ต้องวัด Present p50/p95/p99, 1% low, อาการกระตุก, Fullscreen และวงจรปิด/ถอด Hook |
| **CEF 73 Frame Delivery** | การอ่านพิกเซลจาก GPU Texture ใน Fixture พบภาพใหม่ราว **60 ภาพ/วินาที** แม้สั่ง 75/120/240 FPS; Callback มากขึ้นไม่ได้แปลว่าภาพใหม่เพิ่ม ส่วน Flag แบบ Unlimited ในการทดลองได้ราว 250 ภาพ/วินาที แต่คุมเพดานไม่ได้ | มี Patch แบบจำกัดอัตราที่ Checkout Source แยก แต่ **Build ไม่สำเร็จเพราะขาด Toolchain VS 2017 ที่เข้ากันได้** ยังไม่ได้สร้าง/ติดตั้ง CEF ที่ Patch และไม่ใช่หลักฐานว่าเกมรันได้ 240 FPS |
| **Capture UI v77** | ปรับ Video Capture และ Advanced Capture ให้ใช้ NVIDIA Material components เดิม และแยก Preview/Live Controls; รายงานทดสอบ UI **32/32** พร้อมตรวจ Asset Source/Build ตรงกัน และตรวจ Geometry หน้า Advanced บน CEF บาง Viewport | หน้า Video Capture ยังไม่ผ่านภาพ/ตำแหน่งใน CEF ครบ; Pipeline Design ยังเป็น **UI Preview ไม่ได้บันทึกค่าหรือเปิด Encoder จริง** |
| **OSC / Backend** | Audit แบบอ่านอย่างเดียวแยก Native CEF Host, NodeAPI, Container, Capture, Graphics, Gallery, Adapter และ Hook ตามเจ้าของจริง | การมี Route หรือ HTTP 200 ไม่ยืนยันผล GPU/Game Hook, การบันทึก MP4 หรือการผ่านสิทธิ์ของคำสั่งเขียน |

**รายงานอ้างอิงตามวันที่:** [ผัง Hook และงาน Codex](Project/NVIDIA%20Adapter/OSC%20Adapter/Duluka%20Hook/README.md) · [แผนวัด DX9 กระตุก](Project/NVIDIA%20Adapter/OSC%20Adapter/Duluka%20Hook/docs/DX9-PERFORMANCE-VALIDATION-2026-10-25.md) · [ผลตรวจพิกเซล CEF](Project/NVIDIA%20Adapter/OSC%20Adapter/Duluka%20Hook/docs/CEF-FRAME-DELIVERY-2026-10-25-v1.md) · [CEF 73 Build Gate](Project/NVIDIA%20Adapter/OSC%20Adapter/Duluka%20Hook/docs/CEF73-BUILD-PREPARATION-2026-10-25-v1.md) · [Capture UI v77](Project/Overlay%20On-Screen%20Control/NVIDIA%20NodeAPI/osc/Module/docs/CAPTURE-UI-REDESIGN-20261025.md) · [OSC / Backend Audit](docs/osc/OSC-BACKEND-FULL-ARCHITECTURE-AUDIT-20261025.md)

---

### สถานะ Capture ต่างเครื่อง — 25 ตุลาคม 2569 (รอบเย็น)

ผลใหม่ของ **MateBook Branch `intel/duluka-capture`** คือ I3-B Synthetic **ผ่าน 2,056 / ล้มเหลว 0 / ข้าม 33** และผล QA ของ Agent C สำหรับ I3-C แบบ Synthetic **ผ่าน 1,938 / ล้มเหลว 0 / ข้าม 0** ซึ่งยังเป็นเพียงคำแนะนำให้รับงานในส่วน Synthetic เท่านั้น **ไม่ใช่ผลทดสอบหรือการ Deploy บน AORUS `Stable`**. Intel Live Capture ยังคงถูกล็อก และ B1/B2–B8 ยังมีงานค้าง อ่าน [สถานะทั้งสองเครื่อง](docs/WORKTREE-STATUS-20261025.md)

---

## สถาปัตยกรรมเบื้องหลัง Flagship ReBuild

ผังนี้เป็น **ภาพรวมความรับผิดชอบของระบบ** ไม่ใช่คำรับรองว่าการเชื่อมต่อทุกเส้นทางพร้อมใช้งานในรุ่น Public

```mermaid
flowchart TB
    User["ผู้ใช้ / เกม / เดสก์ท็อป"] --> Launcher["Launcher.Cef"]
    Launcher --> Container["NVIDIA Container + Config"]
    Container <--> Node["NodeAPI / Service Bridges"]
    Node <--> Host["Native OSC Host"]
    Host --> CEF["CEF / Angular OSC"]
    CEF --> Mods["NEXT Mods: Freestyle / Profiles / Filter / Motion"]
    Container <--> Adapter["OSC Adapter"]
    Adapter --> Hook["D3D9 / D3D9Ex / D3D11 Hook + Renderer"]
    Hook -. "Experimental Frame Transport" .-> Host
    Container <--> Capture["NVIDIA Capture"]
    Capture --> GPU["Graphics / GPU Identity / Frame Sources"]
    Capture --> Encoder["NVENC / FFmpeg Engines"]
    Capture --> Audio["WASAPI / Audio-Video Timing / Mux"]
```

### ผังสถาปัตยกรรม Capture — คำสั่งและเส้นทางสื่อ

ระบบ Capture แยก **Control Plane** (OSC / NodeAPI / Container) ออกจาก **Media Plane** (GPU / Audio / Encoder / ไฟล์) อย่างชัดเจน โดย **NvCapture เป็นเจ้าของการอัด การเลือกจอและผลลัพธ์ไฟล์จริง** ผังนี้แสดงความรับผิดชอบตาม Source/สัญญา API ไม่ได้ยืนยันว่าทุก Endpoint เปิดใช้งานใน Runtime แล้ว

```mermaid
flowchart LR
    OSC["OSC / หน้า Capture"] <--> NODE["NodeAPI :59011"]
    NODE <--> CONT["NvContainer :59012\nPolicy + Supervisor"]
    CONT <--> WORK["NvCapture.exe :59077\nเจ้าของ Media"]
    WORK --> BACK{"เลือก Backend"}
    BACK --> NAT["Duluka: DXGI → Native NVENC H.264"]
    BACK --> FF["FFmpeg: ddagrab/gdigrab → Encoder"]
    NAT --> MP4["SessionResult → MP4"]
    FF --> MP4
    AUD["WASAPI System/Mic ถ้าเปิดใช้"] -. "Timing / Mux" .-> MP4
    WORK --> PNG["เลือกจอ → FFmpeg ภาพเดียว → PNG"]
    WORK -. "สถานะจริง / ผลลัพธ์" .-> CONT
    NODE -. "แจ้งบันทึกสำเร็จเมื่อพิสูจน์ได้" .-> OSC
```

**ข้อจำกัด:** คำสั่งเขียนของ Container ปิดโดยค่าเริ่มต้นและต้องยืนยันพร้อมตรวจ Worker จริง ส่วน OSC บางคำสั่งยังผ่าน Compatibility Route เดิม การทดสอบ NVENC แบบ Synthetic **ไม่เท่ากับ** อัดจอจริงครบวงจร Screenshot เป็นเส้นทางแยกจาก Record และ OBS/NvFBC ยังไม่พร้อมใช้งาน อ่าน [ผัง Capture ฉบับเต็ม พร้อม Media Pipeline และเกณฑ์ทดสอบ](Project/NVIDIA%20Capture/README.md)

### โครงสร้าง Source Code

```text
Project/
├── Launcher.Cef/                 ตัวเปิดโปรแกรมและระบบ CEF
├── NVIDIA Container/             บริการควบคุมโปรเซส
├── NVIDIA Config/                การตั้งค่าระบบ
├── NVIDIA Graphics/              ส่วนที่เกี่ยวข้องกับ Graphics
├── NVIDIA Capture/               Capture / Recording Engine
├── NVIDIA Adapter/               API Probe, Hook และ Render Adapter
├── Overlay On-Screen Control/
│   ├── NVIDIA NodeAPI/
│   │   ├── osc/                   OSC UI และ Mods
│   │   ├── tests/                 ชุดทดสอบระบบ
│   │   └── tools/                 QA และเครื่องมือตรวจสอบ Runtime
│   └── NVIDIA OSC/               Native Host
└── FFmpeg/                        ส่วนที่เชื่อมต่อ FFmpeg
```

**Source ไม่ใช่ Runtime:** โค้ดใน Repository, ไฟล์ Build ที่สร้างในเครื่อง, Runtime ที่ติดตั้งอยู่ และ Branch `Stable` บน GitHub อาจ **ไม่ใช่เวอร์ชันเดียวกัน** การ Commit โค้ดใหม่ไม่ได้ทำให้ Runtime หรือ Installer อัปเดตอัตโนมัติ

### ความจริงของการรองรับ Graphics API

Adapter มีโค้ดรองรับเส้นทาง D3D9/D3D9Ex และ D3D11 แล้ว แต่ผลทดสอบจริงยังแตกต่างกันตาม API และสถานการณ์ **การตรวจพบ Graphics Module ไม่ใช่หลักฐานว่าเรนเดอร์ Overlay ได้จริง**

อย่าเพิ่งโฆษณา D3D10, D3D12, Vulkan หรือ OpenGL ว่าเป็น Renderer ที่รองรับแล้วเพียงเพราะมีตัวตรวจจับ API

อ่าน [สถานะการพัฒนา Hook](Project/NVIDIA%20Adapter/OSC%20Adapter/Duluka%20Hook/IMPLEMENTATION-STATUS.md) เพื่อดูผลทดสอบและข้อจำกัด ณ เวลาที่บันทึก

---

## มีหลักฐานก่อนค่อยประกาศว่าพร้อม

ตัวอย่างหลักฐานที่บันทึกไว้จากการทดสอบเฉพาะระบบ:

| การทดสอบ | ผลที่บันทึกไว้ | สิ่งที่ **ยังยืนยันไม่ได้** |
|---|---|---|
| Freestyle V5 Node Regression — **23 ต.ค. 2569** | **135 ผ่าน / 0 ไม่ผ่าน** ในชุดที่เลือก | NEXT พร้อมเป็น Public Release |
| OSC CEF Combined — **23 ต.ค. 2569** | **18 / 18 ผ่าน** ในรอบที่บันทึก | Runtime ใหม่ทุก Build จะผ่านเหมือนกัน |
| OSC CEF Source Preview รอบถัดมา — **23 ต.ค. 2569** | พบ Native Controls ครบ 12 และตรวจ Closed/Idle แล้ว | การเปิด Native Host สำเร็จตลอดวงจร |
| ทดสอบ Game Profiles บนโน้ตบุ๊กหลาย GPU — **ผู้พัฒนารายงาน 24 ต.ค. 2569** | พบ GPU แยกกัน เลือกการ์ดได้ เกมเรนเดอร์ผ่าน GPU ที่เลือกจริง และบันทึกค่าไว้ได้หลัง Restart | ยังไม่ได้ยืนยันซ้ำอย่างอิสระหรือกับเกมและ GPU ทุกประเภท |
| D3D11 Hook Smoke — **22 ต.ค. 2569** | **9 Presents / 6 Composed Frames** | ใช้งานได้กับทุกเกม |
| DX9 Interactive Smoke — **22 ต.ค. 2569** | เครื่องมือทดสอบติดข้อจำกัด Foreground Window | ผ่านการทดสอบ DX9 กับเกมจริง |

งานหลักที่กำลังให้ความสำคัญคือ **ความถูกต้องของข้อมูล Capture**, **รายงานความล้มเหลวตามจริง**, **GPU Adapter / LUID Safety**, **Host-Hook Synchronization**, **OSC Motion/Input ที่ไม่รบกวนเกม** และ **Regression Tests**

- [ประวัติ Commit ล่าสุด](https://github.com/ScotcsDuluka/ShadowPlay-NEXT/commits/Stable)
- [Build Protocol รุ่นเก่า](docs/BUILD_PROTOCOL.md)
- [รายละเอียดสถาปัตยกรรม Capture](Project/NVIDIA%20Capture/ENGINE-REALTIME-ARCHITECTURE.md)
- [แผนจัดระเบียบ Repository](docs/REPOSITORY-REBUILD-PLAN.md) — ยังเป็นแผน ไม่ใช่การย้ายโปรเจกต์ที่เสร็จแล้ว

> [!WARNING]
> **Commit โค้ดผ่าน ≠ Tests ผ่าน ≠ Deploy Runtime สำเร็จ ≠ เปิดให้ดาวน์โหลด Public Installer แล้ว**
>
> อย่าตีความว่า GitHub Pages และโปรแกรมในเครื่องอัปเดตทันกันเสมอ โดยเฉพาะเมื่อมีหลายระบบพัฒนาพร้อมกัน

---

## ความต้องการของระบบและความเข้ากันได้

- **แพลตฟอร์ม:** พัฒนาสำหรับ Windows x64 เป็นหลัก รุ่น Windows ที่รองรับจริงจะต้องระบุและตรวจสอบในแต่ละ Release
- **GPU / Encoder:** ขึ้นอยู่กับ Pipeline; **Native NVENC ต้องใช้ NVIDIA GPU และ Driver ที่รองรับ** ส่วน FFmpeg อาจมีทางเลือกอื่นเมื่อ Backend นั้นพร้อมและผ่านทดสอบ
- **Runtime:** **OBT3 รุ่นเดิมใช้ .NET 10 Desktop Runtime** ส่วนข้อกำหนดของ NEXT ต้องสรุปตาม Build ที่จะเผยแพร่อีกครั้ง
- **เกม:** ระบบป้องกันโกง, ระดับสิทธิ์โปรเซส, Graphics API, Fullscreen Mode, GPU/Adapter และ Protected Content อาจส่งผลต่อการใช้งาน ไม่มีการรับประกันว่าจะใช้ได้กับทุกเกมหรือข้ามระบบป้องกันเนื้อหาได้
- **ประสิทธิภาพ:** ไม่กล่าวอ้างว่า FPS ไม่ตก, ไม่มี Latency หรือไม่มี Overhead โดยไม่มีผลวัดจริงพร้อมรายละเอียด Hardware/Settings

### ดาวน์โหลด

**ต้องการติดตั้งโปรแกรมที่เปิดให้ใช้แล้วตอนนี้?** ใช้ [NVIDIA ShadowPlay OBT3 รุ่นเดิม](https://github.com/ScotcsDuluka/NVIDIA-Shadowplay/releases/tag/Release-OBT-3) และอ่านข้อกำหนดของ Release นั้นก่อน

**ต้องการทดสอบ ShadowPlay NEXT CBT1?** โปรเจกต์ยังเตรียมการอยู่ **ยังไม่มีการประกาศตัวติดตั้งหรือหน้าเปิดรับสมัครแบบ Public ที่นี่**

ไม่ควรดาวน์โหลดไฟล์ Build ที่พบระหว่างการพัฒนามาติดตั้งแล้วถือว่าเป็นเวอร์ชันที่ผ่านการรับรอง

---

## การมีส่วนร่วมและระเบียบการพัฒนา

Repository นี้กำลังเปลี่ยนแปลงอย่างรวดเร็วจากหลายส่วนของระบบ **ขอให้แยกขอบเขตงานและรักษาข้อมูลของกันและกัน**

1. อ่านเอกสาร Owner/Contract/สถานะ/Tests ที่เกี่ยวข้องก่อนแก้ไข
2. หากเป็นผู้ร่วมพัฒนาภายนอก ควรใช้ Branch แยกเมื่อเหมาะสม
3. Commit เฉพาะไฟล์ที่รับผิดชอบ **ห้ามรวมไฟล์ Dirty ของงานอื่นโดยไม่ตรวจสอบ**
4. รัน Tests ที่เกี่ยวข้องและบันทึกสภาพแวดล้อม ข้อจำกัด และหลักฐาน
5. แยก Source, Build ที่เตรียมไว้, Runtime ที่ติดตั้ง และ Public Release ออกจากกัน
6. ส่ง Pull Request ที่ตรวจสอบได้ พร้อมขั้นตอนทำซ้ำปัญหา

การย้ายไฟล์จำนวนมากหรือแยก Repository ต้องผ่านการตรวจ Dependency และแผนย้อนกลับก่อน ดู [Repository Rebuild Plan](docs/REPOSITORY-REBUILD-PLAN.md) และ [Build Protocol รุ่นเก่า](docs/BUILD_PROTOCOL.md)

**ห้ามส่งรหัสผ่าน ข้อมูลส่วนตัว ไฟล์กรรมสิทธิ์ของ NVIDIA ไฟล์ที่แกะจากผลิตภัณฑ์โดยไม่ได้รับอนุญาต หรือส่วนประกอบที่ไม่มีสิทธิ์เผยแพร่**

## สิทธิ์และที่มาของซอฟต์แวร์

นี่คือ **โปรเจกต์อิสระที่ไม่เป็นทางการ** ไม่ใช่ผลิตภัณฑ์ของ NVIDIA และไม่ได้รับการรับรองจาก NVIDIA

Repository มี [ไฟล์ MIT License](LICENSE) และ [Third-Party Notices](LICENSE.NOTICE) สำหรับโค้ดของโปรเจกต์และส่วนประกอบที่ระบุไว้ **MIT License ระดับ Repository ไม่ได้ให้สิทธิ์ในการเผยแพร่ NVIDIA Assets, ไฟล์กรรมสิทธิ์ หรือองค์ประกอบจากบุคคลที่สามซึ่งใช้สัญญาอนุญาตอื่น** ต้องตรวจต้นทางและสิทธิ์ของแต่ละไฟล์ก่อนนำไปแจกจ่าย

สถาปัตยกรรมปัจจุบันมีทรัพยากร NVIDIA OSC แบบต้นฉบับและ Mods ที่พัฒนาเพิ่มเติม **การใช้ในเครื่องเพื่อพัฒนา กับการรวมไฟล์เหล่านี้ในตัวติดตั้ง CBT1/OBT1 สำหรับเผยแพร่ เป็นคนละเรื่องที่ต้องตรวจสิทธิ์โดยตรง**

**เครื่องหมายการค้า:** NVIDIA, GeForce และ ShadowPlay รวมถึงเอกลักษณ์ทางภาพ เป็นเครื่องหมายการค้าของ NVIDIA Corporation หรือเจ้าของที่เกี่ยวข้อง

---

## ผู้พัฒนาและชุมชน

สร้างและพัฒนาโดย **[ScotcsDuluka](https://github.com/ScotcsDuluka)** พร้อมความช่วยเหลือด้านการทดสอบและข้อเสนอแนะจากชุมชน รวมถึง **ApiwitKaemanee** (เครดิต QA ของยุค Legacy)

- **[เว็บไซต์ ShadowPlay NEXT](https://scotcsduluka.github.io/ShadowPlay-NEXT/)** — อยู่ในช่วง ReBuild เนื้อหาเว็บไซต์บางส่วนอาจยังเป็นรุ่นเดิม
- **[เว็บไซต์ OBT3 รุ่นเดิม](https://scotcsduluka.github.io/NVIDIA-Shadowplay/obt3.html)**
- **[ประวัติ Commit](https://github.com/ScotcsDuluka/ShadowPlay-NEXT/commits/Stable)** — ประวัติ Source Code ไม่ใช่หลักฐานว่า Deploy แล้ว
- **[GitHub Issues](https://github.com/ScotcsDuluka/ShadowPlay-NEXT/issues)** — รายงานบั๊กพร้อมขั้นตอนทำซ้ำ
- **[Discord Community](https://discord.gg/v5qUGVD3jZ)** — ข่าวสารและการพูดคุย

<div align="center">

---

### **THE FLAGSHIP WAS BUILT. NOW IT'S BEING REBUILT.**

**SHADOWPLAY NEXT · เตรียม CBT1 · เป้าหมาย OBT1: 01.01.2027**

*สิ่งที่คุณเห็น เป็นเพียงส่วนหนึ่งเท่านั้น*

**[English](README.md) · ไทย**

</div>
