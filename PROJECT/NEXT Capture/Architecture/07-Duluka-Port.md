[หน้าหลัก](README.md) · [Engine และผลการบันทึก](03-Engines-and-Media.md) · [แผน P0–P15](05-Roadmap.md)

# 07 · แผน Port Duluka Capture เดิม

**แผน P7–P13** ใช้ระบบเดิมเป็นฐานเทียบพฤติกรรมและผลทดสอบ พอร์ต NVENC ไป C++ ส่วนการควบคุม ภาพ เสียง เวลาและสื่อไป Rust ดู [ขอบเขต C ABI](03-Engines-and-Media.md)

> เจ้าของโปรเจกต์ประเมินจากความทรงจำว่า NVIDIA และ Audio ของ Duluka เดิมอาจเสถียรราว 80% ใช้ข้อมูลนี้กำหนดลำดับการตรวจและการนำกลับมาใช้ ยังไม่มีนิยามหรือชุดวัดรวมที่ยืนยันเปอร์เซ็นต์ดังกล่าว

## 1. ผลที่มีหลักฐานเดิม

| ส่วน | สิ่งที่รายงานเก่าแสดง | ขอบเขตที่ต้องรักษาไว้ในการตีความ |
|---|---|---|
| DXGI + NVENC | [FPS Matrix](../../../docs/reports/W1-FPS-MATRIX-REPORT.md) และ [Final Acceptance](../../../docs/reports/W1-FINAL-ACCEPTANCE-REPORT.md) รายงานบน GTX 1080 Ti ว่าผ่านเคส 30, 60, 120, 144, 240 FPS และวิดีโออย่างเดียว | ชุดสั้น ภาพต้นทางที่เปลี่ยนจริงประมาณ 55–62 FPS ในรอบวัด 240 FPS มีเฟรมซ้ำตาม CFR และใช้การรวมไฟล์แบบเดิม |
| เสียงระบบ | [P3-D Sidecar](../../../docs/reports/W1-P3D-PRODUCTION-SIDECAR-REPORT.md) รายงานการทดสอบเสียงจริง 15 นาที วิดีโอ 900.035 วินาที เสียง 900.032 วินาที ผลต่างระยะเวลาตามรายงาน −2.7 ms, WAV dropped = 0 | พิสูจน์เส้นทาง Sidecar และการรวมไฟล์รอบสองในรุ่นนั้น ผลต่างความยาวไฟล์อย่างเดียวบอกความตรงปากตลอดคลิปไม่ได้ |
| ไมค์และหลายแทร็ก | รายงาน 12 ก.ย. พบ mic-only ล้มที่ LiveMux ต่อมารายงาน P3-D วันที่ 13 ก.ย. มีเคส mic-only 5 นาทีผ่าน และกรณีไมค์จบก่อนที่เสียงระบบยังเขียนต่อได้ | รายงานยังระบุว่าอุปกรณ์ไมค์จริงของเจ้าของไม่ยืนยัน ต้องทดสอบนโยบายปลายแทร็กของ Native ใหม่ |
| Native H.264 + AAC | [AORUS Session](../../../docs/reports/aorus-desktop-native-20261029/session-continuation-221431/NATIVE-AV-CONCURRENT-SESSION-HANDOFF.md) รายงาน 130/130 และชุดสอง Session 40/40 ผ่านซ้ำอีกสามรอบ มีการถอดรหัสจริง | ใช้ฮาร์ดแวร์ NVENC จริง แต่ภาพ BGRA และเสียง PCM เป็นข้อมูลสังเคราะห์ ชุดทดลองจำกัด 640×480, 30 fps, 12 เฟรมวิดีโอ และ 19 บล็อก PCM |
| เวลาและความต่อเนื่อง | [Desktop A/V Continuity](../../../docs/reports/aorus-desktop-native-20261029/av-continuity/DESKTOP-AV-CONTINUITY-HANDOFF.md) รายงาน 34/34 รวมการจำลอง 30 นาที | ตรวจตรรกะนาฬิกาแบบออฟไลน์ ยังต้องพิสูจน์การเชื่อมกับอุปกรณ์จริง |

ผลทั้งหมดเป็นหลักฐานจากรายงานเดิม คนละรุ่นและคนละเงื่อนไข รอบจัดทำเอกสารนี้ตรวจซอร์สและเทียบไฟล์เท่านั้น

## 2. ต้นทางที่ใช้ได้และไฟล์ที่ต้องระวัง

- ต้นทางในเครื่องอยู่ที่ `PROJECT/Close Project/NVIDIA Capture/EngineCapture/` เรียกว่า **E** ในตาราง และ **D** หมายถึง `E/Duluka Capture/`
- ต้นทางใน Git ก่อนปิดโครงการคือ `f4f143a1fcecd7fcd4403036f1e888ebc76ea3df` ที่ `Project/NVIDIA Capture/EngineCapture/` เป็น parent ของ `f7ca1f547a`
- ตรวจวันที่ 27 ธันวาคม 2026 เทียบไฟล์ `.vb`, `.cs`, `.vbproj` และ `.csproj` ภายใต้กลุ่มที่ระบุ ตัดโฟลเดอร์ build ออก ยอมรับความต่างของ CRLF/LF เท่านั้น จำนวนนี้ไม่รวม DLL, dependency ภายนอก หรือการยืนยันว่าคอมไพล์ได้

| กลุ่ม | ตรงกับ Git | สิ่งที่ต้องทำก่อน Port |
|---|---:|---|
| `D/Encoding/NVENC/` | 8/8 | เก็บ Encoder Backend และ Internal ทั้งชุด |
| `D/Audio/DulukaEngine.Audio/` | 6/6 | คง Session, ประเภทข้อมูล, การแปลง PCM และพฤติกรรม Stop |
| `D/Audio/DulukaEngine.Audio.Wasapi/` | 6/6 | คง COM interop, การติดตาม position และ packet timestamp |
| `D/Video/DXGI Desktop Duplication/` | 11/13 | ตรวจสองไฟล์ที่ต่างกันเป็นคู่ก่อนเลือกต้นทาง |
| `D/Audio/Native/` | 0/3 | ทั้งสามไฟล์ไม่มีใน commit ที่เทียบ เก็บซอร์ส MfAac ในเครื่องไว้พิจารณา |
| `D/Recording/Native/` | 3/15 | มีอีก 12 ไฟล์นอก commit นี้ รวม AvSink, Mux และ Timeline ต้องตรวจแยก |
| `D/Tests/Encoder/` | 11/11 | รักษา contract, concurrency, fault และ lifecycle tests |
| `E/AudioOffline.Tests/` | 3/3 | ใช้ชุดทดสอบออฟไลน์เดิมก่อนเปิดอุปกรณ์ใด ๆ |
| `E/DesktopNvencSmoke.Tests/` | 12/12 | แยกส่วนที่ใช้ซ้ำได้ออกจากข้อกำหนดตายตัวของชุด Synthetic |
| `E/DesktopNvencSessionChaos.Tests/` | 3/3 | เก็บกรณี queue เต็ม, buffer reuse, สอง Session และการหยุดกลางทาง |

**ความต่าง DXGI** ฉบับในเครื่องมี `DdagrabBackend.Worker.vb` ที่เรียก `FrameTransaction.ExecuteSkipping` และ `FrameTransaction.vb` ที่เพิ่มทางข้ามการสร้างเฟรมเมื่อมีเฉพาะการขยับเมาส์ ตรวจให้ครบทั้งการไม่นับเป็นเฟรมภาพใหม่และการคืน `ReleaseFrame` ครั้งเดียวต่อการ acquire ที่สำเร็จ หลีกเลี่ยงการยกเพียงไฟล์ใดไฟล์หนึ่ง

**ขั้นแรกของการ Port ในอนาคต** จัดทำรายการต้นทางและ hash ของไฟล์ที่เลือกพร้อม dependency จากเครื่องก่อนแตะโค้ด เปรียบเทียบเวอร์ชันอีกครั้ง หากใช้ Git เพียงชุดเดียวจะขาด 15 ไฟล์ในสองกลุ่ม Native ข้างต้น อย่าเขียนทับแฟ้มเก็บถาวรหรืออ้าง Build จาก `Close Project` เป็นทางถาวร

## 3. ย้ายส่วนไหน เขียนส่วนไหน

| ลำดับ | แนวทาง |
|---|---|
| A · แยกฐานเดิม | เก็บ VB.NET / C# และผลทดสอบเดิมไว้อ้างอิง แยกการ build ระบบใหม่ออกจาก Close Project และ .NET |
| B · แปลงสัญญา | ย้าย Core, Video และ Encoder Contracts เป็น Rust แทน Vortice ด้วย windows-rs กำหนด ownership ของ COM และ C ABI ก่อนเชื่อม SDK |
| C · พอร์ต NVENC และ WASAPI | เทียบ NvencEncoderBackend.vb กับ C++ NVENC เลือก GPU ด้วย LUID พอร์ต AudioEngineSession.cs, WasapiPositionCapture.cs และ AudioPositionTracker.cs เป็น Rust พร้อมกรณีทดสอบ |
| D · ประเมิน Native Mux | ตรวจ `NativeAvMp4Stager.cs`, `NativeAvFullDecodeVerifier.cs`, `NativeMp4VideoMuxer.cs`, `NativeAacM4aStager.cs` และ `DesktopAvSessionClock.cs` แล้วพอร์ตเป็น Rust ทดสอบขนาดภาพ FPS และจำนวนแทร็กที่ต่างจากค่าคงที่เดิม |
| E · เขียนส่วนเชื่อม | สร้าง Duluka Adapter กับ IPC สำหรับคำสั่งและหลักฐาน ผูกงานกับ RecordingSession เดียว รองรับการหยุดและตรวจการเชื่อมกลับโดยให้เฟรมอยู่ใน Duluka ตลอด ไม่ส่งผ่าน IPC ไปยัง Controller |
| F · ตัดส่วนที่ขัดกับเป้าหมาย | ใช้พฤติกรรมของ `CaptureSession.vb` และ `AudioSidecarSink.vb` เป็นตัวเทียบ แยก LiveMux และการรวมผ่าน FFmpeg ออกจาก Duluka Native ไม่นำ REST host เก่า, UI, config เดิมทั้งชุด หรือโปรแกรมจาก bin/obj ไปติดตั้ง |

การที่รายงาน Sidecar ใช้ได้ไม่ยืนยันว่า `AudioSidecar.vb` ใน FFmpeg Backend ทุกทางทำงาน ต้องแยกจาก `AudioSidecarSink.vb` ที่รับ PCM ของ Session และตรวจเส้นทางเรียกจริง

## 4. ลดเวลาทดสอบโดยใช้หลักฐานเดิมให้ถูกจุด

| สิ่งที่เปลี่ยน | การตรวจขั้นต่ำสำหรับรอบนั้น |
|---|---|
| เปลี่ยนเฉพาะคำสั่งหรือ UI | ใช้ Test Engine ตรวจ Start, Stop และการกลับมาเชื่อม ไม่ต้องรันตาราง GPU ทั้งหมด |
| ย้ายโปรเจกต์โดยตรรกะเดิมคงอยู่ | Build ปลายทาง ตรวจ dependency และรันชุดทดสอบออฟไลน์ที่เกี่ยวข้อง เปรียบเทียบพฤติกรรมกับตัวอย่างเดิม |
| เปลี่ยนตัวเชื่อม DXGI/NVENC หรืออายุ Texture | ทดสอบคืนเฟรม, cursor-only, LUID ผิด, reset และ Synthetic GPU → H.264 → ถอดรหัส |
| เปลี่ยน Audio, Clock หรือ Mux | ทดสอบ PCM ที่รู้จำนวน sample, ปิดทั้งคู่, System, Mic, ทั้งสอง, หนึ่งแทร็กจบก่อน, drain และการถอดรหัสครบ |
| เปลี่ยนขอบเขตโปรเซสหรือการกู้คืน | ทดสอบตัดการเชื่อมต่อ หยุดระหว่างเริ่ม Engine ล้ม Journal ค้าง และผลไฟล์ไม่สมบูรณ์ |
| เตรียมรับรองการใช้งาน | รันทดสอบรวมตามเส้นทางที่เปิดใช้จริง ตรวจว่าไม่มี FFmpeg ใน Duluka Native และบันทึกผลตาม GPU, driver, codec, FPS และอุปกรณ์เสียง |

ก่อนเปิดงานทดสอบจริงต้องมีขอบเขตที่อนุญาตและฉากที่เคลียร์ความเป็นส่วนตัว ระบุการเปิดไมค์และเสียงระบบแยกกัน เก็บผลเดิมเป็นข้อมูลเปรียบเทียบและรายงานว่ารอบใหม่ทดสอบส่วนใด ข้ามส่วนใด และยังมีความเสี่ยงตรงไหน
