# 05 · Roadmap P0–P15

[ภาพรวม](README.md) · [Duluka](03-Engines-and-Media.md) · [การเชื่อมระบบ](04-Integration.md)

**29 ธันวาคม 2026 · [P14 Gateway](P14/README.md) และ [P15 Overlay](P15/README.md) ผ่านการเชื่อมต่อใน TEST ด้วยภาพสังเคราะห์** ตรวจหน้า Video capture และกด Record / Stop ใน CEF 128 ที่แยกสำหรับ TEST แล้ว ตรวจคีย์ลัดบน DEV ขณะ Idle แล้ว ยังต้องตรวจคีย์ลัดขณะอัดบนชุดติดตั้ง งาน P13 ที่เกี่ยวกับไมค์และการกู้แหล่งภาพจริงยังเปิดอยู่

## ฐานเดิม P0–P5

เก็บ 18 รายการที่ทำไว้เป็นหลักฐานเดิม ยกเลิกการนับแบบ 18/37 และลำดับ P6–P11 เดิม ผลทดสอบ Synthetic ไม่ยืนยันการอัดด้วย Duluka

### P0 · [Architecture และสัญญาข้อมูล](P0/README.md)

- [x] กำหนดขอบเขตและเจ้าของงาน
- [x] ระบุสัญญาคำสั่งและผล
- [x] กำหนดเกณฑ์ตรวจรับ

### P1 · [Runtime และ Configuration](P1/README.md)

- [x] เปิด Runtime เดียวต่อ session
- [x] ตรวจและบันทึก config
- [x] ตรวจตำแหน่งข้อมูลและ log

### P2 · [Session Manager](P2/README.md)

- [x] ติดตามสถานะงาน
- [x] ป้องกันคำสั่งซ้ำและคำสั่งเก่า
- [x] บันทึก Journal และจัดการ Unknown

### P3 · [CLI และ Named Pipe](P3/README.md)

- [x] เชื่อม CLI กับ Runtime
- [x] ตรวจคำขอและสิทธิ์
- [x] ติดตาม Snapshot และ Event

### P4 · [Test Engine](P4/README.md)

- [x] จำลองการเริ่มและหยุด
- [x] ทดสอบเหตุการณ์สลับและคิวเต็ม
- [x] แยกผลจำลองจากระบบจริง

### P5 · [Hardware Discovery](P5/README.md)

- [x] ตรวจ GPU จอ เสียงและพื้นที่
- [x] ประเมินแผน Manual และ Auto
- [x] ทดสอบจอหายและทรัพยากรไม่พร้อม

[สัญญาเดิม](P0/Contracts.md) · [เกณฑ์เดิม](P0/Acceptance.md) · ผลทดสอบสะสม P1–P5 ตามลำดับ 11, 23, 24, 29 และ 32 รายการ

## แผนใหม่ P6–P15 · Rust + C++

ใช้ [ข้อตกลง Rust และ C ABI](03-Engines-and-Media.md) เป็นเกณฑ์ร่วม พอร์ตพฤติกรรมและกรณีทดสอบจากระบบเก่า โดยไม่อ้างอิง assembly เดิมในระบบใหม่

### P6 · NEXT Capture เป็น Engine Controller ใน Rust

- [x] แยก job ออกจาก RecordingSession ปรับสัญญา config, capabilities, Start, Stop, Status และ Result ให้เลือก Duluka / NVENC ได้โดยไม่ผูกกับ ffmpeg หรือ marker-30
- [x] ตรวจรับเมื่อทดสอบ Adapter จำลอง ค่ารุ่นเก่าไม่ถูกแปลงเงียบ ๆ และไม่เปิด Start เมื่อ Engine ยังไม่พร้อม

[ผล P6 และวิธีเลือก Engine](P6/README.md) ผ่าน 35/35 ด้วย Adapter จำลอง

### P7 · แยกงาน Port เป็น Rust และ C++

- [x] ทำรายการซอร์ส dependency และชุดทดสอบ NVENC / WASAPI ตาม [แผน Port](07-Duluka-Port.md) แยกส่วนที่พึ่ง FFmpeg
- [x] วาง Cargo workspace และขั้นตอน build C++ สำหรับ Vendor SDK บันทึกเวอร์ชัน SDK และทดสอบลิงก์ผ่าน C ABI โดยใช้ตัวจำลอง
- [x] ตรวจรับเมื่อสร้างส่วนที่ย้ายในพื้นที่ใหม่ได้ บันทึกผลเทียบฐานเดิมและส่วนที่ต้องเขียนเพิ่ม ไม่มีการแก้ระบบเก่า

[ผล P7](P7/README.md) ผ่าน 6/6 แบบจำลอง ยังไม่ได้ตรวจ SDK จริง

### P8 · Duluka RecordingSession และ Clock ใน Rust

- [x] กำหนด sessionId, clock, state, timeline, การยกเลิกและการคืนทรัพยากร
- [x] ตรวจรับเมื่อทดสอบเริ่ม หยุดระหว่างเริ่ม และเริ่มรอบใหม่โดยไม่มี session ซ้อนหรือ callback ข้ามงาน

[ผล P8](P8/README.md) Duluka ผ่าน 12/12 รายการ

### P9 · Video Source ใน Rust และ NVIDIA NVENC ใน C++

- [x] เชื่อม DXGI → Frame Router → Composition Surface → NVENC H.264 ตรวจ GPU และจอจริงก่อนเริ่ม
- [x] ตรวจ C ABI เมื่อเวอร์ชันไม่ตรง กรณีหลาย GPU และ Stop ขณะ NVENC ยังใช้ texture ตรวจการคืน packet และทรัพยากรทั้งเมื่อสำเร็จและล้มเหลว
- [x] ตรวจรับเมื่อตรวจ packet และเวลาได้ ปฏิเสธ LUID ผิด กู้แหล่งภาพโดยคง session เดิม และปิด API ที่ยังไม่ผ่าน

[ผล P9](P9/README.md) ทดสอบ GPU จริงด้วยภาพสังเคราะห์ รอตรวจ DXGI ภายใต้ขอบเขตที่อนุญาต

### P10 · Audio WASAPI และ Audio Sync ใน Rust

- [x] Port เสียงระบบและไมค์ แยกตัวเลือกและแทร็ก ใช้เวลาเดียวกับวิดีโอ
- [x] ตรวจรับเมื่อทดสอบปิดเสียง เปิดทีละแหล่ง เปิดคู่และอุปกรณ์หายด้วยข้อมูลทดสอบ วัด drift และกำหนดเกณฑ์ก่อนตรวจรับ

[ผล P10](P10/README.md) ผ่าน 22 รายการ ใช้เสียงจำลอง

### P11 · Native AAC, MP4, Verification และ Recovery ใน Rust

- [x] รวมวิดีโอและ AAC ระบายข้อมูล ปิดไฟล์ กู้ไฟล์ค้าง และตรวจสื่อ
- [x] ตรวจรับเมื่อทดสอบจบปกติ หยุดกลางทาง พื้นที่หมดและไฟล์เสีย ไม่รายงาน Saved เมื่อหลักฐานไม่ครบ ไม่มี FFmpeg ใน pipeline

[P11 Native Media](../../Duluka%20Capture/crates/media) ตรวจ NVENC + AAC ด้วย Media Foundation ผ่าน 60 เฟรมสองแทร็ก (ต่าง 5.33 ms), 30 เฟรมแทร็กเดี่ยวทั้งสองแบบ และภาพล้วน ตรวจไฟล์ตัดครึ่งและจำลองพื้นที่หมด กู้ได้เฉพาะไฟล์พักที่ปิดสมบูรณ์และมีข้อมูลคาดหมายเดิม ยังไม่ต่อคำสั่ง Stop จริง

### P12 · [NEXT Capture ↔ Duluka Capture ผ่าน Rust IPC](P12/README.md)

- [x] เชื่อม Adapter จริงกับ CLI ผ่าน worker Rust แบบ process แยก ส่งแผนที่ตรึงไว้และผูก jobId ↔ sessionId ส่งเฉพาะคำสั่ง สถานะและหลักฐานผ่าน IPC
- [x] Start / Status / Stop / Result ผ่าน Synthetic NVENC: จบ 60/60 เฟรม, Stop 32/32 เฟรม; Start ซ้ำขณะทำงานปฏิเสธ และ Stop ซ้ำคืนผลเดิม CLI เชื่อมใหม่ได้
- [x] TEST Synthetic NVENC เมื่อ Controller ล้มระหว่าง Recording และ Worker ปิด MP4 ได้ ตรวจไฟล์ซ้ำแล้วคืน Partial ให้ job/session เดิม เปิดใหม่ซ้ำได้ ไฟล์เสียคง Unknown และปิด Start
- [x] กรณี Worker ล้มพร้อม Controller หรือไม่มีหลักฐานยืนยันเซสชันยังคง Unknown ห้ามเริ่มซ้ำ

P12 ผ่านขอบเขต Synthetic แบบ TEST เท่านั้น ไม่มีการ Capture หน้าจอ/เกมหรือเสียงจริง ยังไม่เปิดใช้ใน Build-DEV/Container และไม่แทนที่ระบบเดิม

### P13 · [ตรวจการอัด NVIDIA พร้อมเสียง](P13/README.md)

- [x] ทดสอบ DXGI จริงเฉพาะจอที่อนุญาต 3 วินาที ปิดเสียงทั้งคู่: 90/90 frames, Native NVENC/MP4 พร้อมตรวจ full decode
- [x] ตรวจ ACCESS_LOST และการกู้ในฉากทดสอบจริง โดยคง session และ encoder เดิม (จำลองเหตุ ACCESS_LOST ใน TEST; ปล่อย/เปิด DXGI source จริงใหม่โดยคง Session/Encoder เดิม)

- [x] ทดสอบ WASAPI loopback จริงแยกเฉพาะ FxSound + Native Tone: 71/71 frames, AAC stereo 29/29 windows, A/V sync 18.25ms; แก้ media origin และทดสอบ synthetic 3 เคสผ่าน
- [x] ทดสอบไมค์จริงและการล้ม/เปิดใหม่ ภายใต้ขอบเขตที่ผู้ใช้ยืนยัน (Realtek หยุดแบบจำลอง fail-closed และเปิดใหม่อีก session)
- [x] P13 Portable TEST บนเครื่องพัฒนา รวม CRT ในตัว ตรวจ DLL ทั้ง 3 โปรแกรม ทดสอบ PATH เฉพาะ Windows และเทียบขอบเขตกับ tests เดิม (ดู P13/README.md)
- [ ] ยืนยันบน Windows เครื่องสะอาดที่ไม่มี .NET Runtime เพิ่มเติม, VC++ Redistributable, FFmpeg หรือ Close Project และตรวจ Idle ผ่าน Container/UI
- [ ] ตรวจรับเมื่อถอดรหัส MP4 ตรวจภาพ เวลา เสียงและ A/V sync เทียบแผน เก็บหลักฐานแยกตามอุปกรณ์และ API รายการที่ข้ามยังไม่ถือว่าผ่าน

### P14 · NEXT Container

- [x] เชื่อม Gateway สำหรับคำสั่ง ข้อมูลและสถานะ รองรับ Snapshot และ Watch ผ่าน HTTP และ ContainerEvents ใน TEST
- [x] รีสตาร์ตโปรเซส Gateway ในชุด TEST ตามงานเดิมได้โดยไม่หยุดหรือเริ่มงานซ้ำ
- [x] ตรวจรับการรีสตาร์ต NEXT Container User ทั้งชุดบนระบบติดตั้งจริง (DEV Idle, 29 Dec 15:10 ICT; runtime/PID continuity verified)

### P15 · NEXT Overlay UI และ NEXT Helper / NEXT Backend

- [x] [ชุดทดสอบ P15](P15/README.md) สั่ง Record จากสคริปต์ OSC ผ่าน Helper, Backend และ Container ถึง NEXT Capture กับ Duluka Worker แบบ Synthetic
- [x] เปิดบริบท JavaScript ใหม่ ได้งานเดิมและเวลาต่อเนื่อง สั่งหยุดจาก Backend RecordToggle ตรวจผล FullDecode กับไฟล์ MP4 และรับผลครั้งเดียว
- [x] เปลี่ยนโฟลเดอร์ TEST ใน Video capture แล้วกด Record / Stop ใน CEF 128 เซสชันเดียวกัน ตรวจตัวจับเวลา ข้อความ Recording saved และไฟล์จริงในโฟลเดอร์ใหม่ ผ่าน FullDecode 33/33 และ 22/22 เฟรม
- [ ] ทดสอบเส้นทางตรงเมื่อเปิดใช้
- [x] บน DEV ที่ติดตั้งจริง กด Alt+Z เปิดปิดสองรอบและตรวจโฟกัส NEXT OSC128 กด Alt+F9 ขณะ engine_unavailable แล้วสถานะยังเป็น Idle
- [x] ใน TEST ใช้ RecordToggle เริ่มและหยุดงาน ระหว่างอัดใช้ OpenShare ปิดแล้วเปิด CEF ใหม่ งานและเซสชันเดิมยังอยู่ เวลาเดินต่อ และ FullDecode ผ่าน 45/45 เฟรมทั้งสองรอบ
- [ ] ยืนยันคีย์ลัด Windows และการเปิด Overlay ใหม่ขณะอัดงานเดิมบนชุดติดตั้งที่พร้อมอัดจริง

## หลังรอบ NVIDIA

ประเมินตัวเชื่อม C++ สำหรับ Intel Quick Sync และ AMD AMF รวมถึงทางเลือก Software ใน Duluka แยกจากโครงการ Engine อื่น เช่น FFmpeg Standalone และ OBS ทั้งหมดอยู่นอกเกณฑ์ผ่าน P6–P15

### P13–P15 validation update (28 December 2026)

- P12 controller restart journal recovery proved for a completed synthetic result; unresolved launch intents remain Unknown and are not replayed. The existing P12 full/stop native synthetic tests were already verified.
- P13 bounded source recovery implemented and validated with a modeled access-loss/reopen using one real NVENC encoder, one native MP4 mux and two synthetic PCM tracks: 60/60 decoded, source generation 1→2, A/V delta 12 ms, maximum prior-frame hold 133.3334 ms. See [P13 recovery evidence](P13/README.md#p13-recovery-budget-and-owned-source-acceptance-28-december-2026). Physical DXGI access-loss recovery, microphone and full-screen exclusive still pending; no certification inferred from synthetic tests.
- P14 isolated TEST Container Gateway routes and real synthetic Worker passed (9 decoded frames); P15 isolated CaptureUI→Gateway→Worker synthetic route passed (26 decoded frames), and Backend/Helper/OSC standalone tests passed. Production Container/Helper/CEF end-to-end runtime and live recording capabilities remain gated pending separate acceptance; these results do not authorize enabling production capture or replacing Build-DEV.

### P14 isolated acceptance update (29 December 2026 ICT)

- [x] Gateway process replacement, job/session continuity, duplicate request receipts, job-scoped Stop and verified synthetic MP4. A fresh fixed-layout TEST gateway observed the same Recording snapshot; saved 22/22 decoded frames and the matching Idle result.
- [x] Watch initial Unknown, failed callback retry, unchanged-state deduplication, owner loss Unknown and new-runtime Idle. No command replay or automatic Start. The actual Watch task was exercised with owned TEST-only processes.
- [x] Installed DEV Container User restart in Idle passed: exact five approved binaries SHA-verified, Container User PID 31636 -> 20788, same Capture owner PID 32476 and runtimeId 3e54c79fb8a74228a64ab87327ffe333. Both status snapshots HTTP 200, known Idle, capability unavailable/canStart=false, no job. Helper/Backend health HTTP 200. Active live recording and final Product/CEF UI acceptance remain open. The current OSC transport uses HTTP long polling through Helper. No deployment.
- Targeted Release tests 5/5, zero failed/ignored. See [P14 details](P14/README.md) and Build/Build-Validation/NEXT-Capture-P14-Restart/watch-recovery-regression.log.

### P16-P17 update (29 December 2026 ICT)

- [x] P16 isolated CEF actual native Gallery Saved and Recent, exact immutable receipt, original OSC Gallery.dll verified nonuniform 70/128 px output; no duplicate on renderer recreation.
- [x] [P17](P17/README.md) one-shot explicit Desktop TEST controller lane, physical target and exact NVENC preflight, actual 3-second owned scene recording 68/68 decoded, marker proof 33+35, audio off.
- [ ] Production output root mapping, selected source configuration in normal UI, installed HOST and Container, display topology recovery and actual audio integration remain gated; no deployment.

### P16–P17 output and Gallery closure update (29 December 2026 ICT)

- [x] Production output root mapping implemented and tested in isolated fixtures: explicit persisted OSC Gallery path, stable directory identity, no traversal/reparse, immutable accepted-job root, no write probe on preview.
- [x] Gallery blocks unverified pending/final files in the reserved Product output namespace; 11 Gallery storage tests passed. P17 actual approved clip receipt restored with updated TEST Capture and Backend, one Saved/Recent, authentic thumbnail and cache hit, without recording again.
- [ ] Installed Product receipt admission, normal source configuration, physical live recording initiated by the user, host integration and real audio/recovery acceptance remain gated. No deployment.

P16/P17 existing isolated acceptance is complete. This does not close any unchecked P9/P12–P15 item or certify production recording.
- [x] P16–P17: actual CEF Gallery click and rendered authentic thumbnail from the previously approved live Desktop TEST receipt after owner restart; read-only, no Start/Stop or new recording. P16–P17 isolated acceptance complete. Product acceptance remains separate.

### P9/P13 recovery actual-scene acceptance (29 December 2026 ICT)
- [x] Exact physical Output 0 on AORUS, 1680x1050; user-cleared owned bars 3 seconds video-only. Injected TEST source-loss event after frame 15; real DXGI duplication rebuilt once on same physical target, not a simulated frame. One job/session: Starting -> Recording -> Recovering -> Recording -> Verifying -> Idle. Native NVENC/MP4, 65/65 full-decode frames, marker hits 31+34, 2.991 s, sourceRecreations=1, no audio. P9 packet/clock/identity/recovery acceptance and P13 controlled source-recovery checkbox closed. Spontaneous OS ACCESS_LOST, real mic, portable clean machine, installed Product and UI remain unverified.
- [x] P13 actual Realtek mic-only test (14:55 ICT): simulated endpoint stop at 1.078 s, 102 valid mic packets, no Saved file; fresh session reopened same mic, 69/69 decoded frames, authentic scene 33+36, one audio track, A/V skew 5.0917 ms; no system audio. P13 portable clean Windows, broader installed acceptance and spontaneous hardware faults still unverified.
