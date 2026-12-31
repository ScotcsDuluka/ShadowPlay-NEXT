# P7 · ฐานการ Port Duluka เป็น Rust + C++

[Roadmap](../05-Roadmap.md) · [วิธี build](../../../Duluka%20Capture/README.md) · [แผน Port](../07-Duluka-Port.md)

## ฐานที่ใช้เทียบ

โฟลเดอร์ PROJECT/Close Project/NVIDIA Capture/EngineCapture ถูก Git ละเว้น ใช้ [รายชื่อและ SHA-256 ของไฟล์ที่เลือก 153 ไฟล์](../../../Duluka%20Capture/tests/legacy-baseline.csv) อ้างอิงจากโฟลเดอร์นี้ ไม่ใช่ทุกไฟล์ในโปรเจกต์เก่า และไม่ได้ย้าย assembly เดิม

| ซอร์สเดิมใต้ Duluka Capture | Dependency และสิ่งที่ต้องรักษา | การตรวจและงานต่อ |
|---|---|---|
| Encoding/NVENC และ Recording/DulukaEngine.Recording/Composition/NvencRuntimeAdapter.vb | VB.NET, Vortice.Direct3D11 3.6.2, Core, Video และ Encoder Contracts | P7 พอร์ตการตีความรุ่น API ส่วน P9 ใช้ SDK จริง ตรวจ LUID แทนการเลือก NVIDIA ตัวแรก เทียบ DesktopNvencSmoke, DesktopNvencSessionChaos และ DisplaySelection |
| Audio/DulukaEngine.Audio.Wasapi | C#, Windows COM, AudioPositionTracker, ตำแหน่ง device frames, QPC 100 ns และ timestamp error | P10 เทียบ AudioOffline และ DesktopAvContinuity รักษาการจัดการ gap, idle, cursor reset และเวลาถอยหลัง |
| Audio/DulukaEngine.Audio | AudioEngineSession, IAudioSink, AudioPcm16 | P7 พอร์ต float เป็น PCM16 ส่วน P10 ทำ System / Mic และ sync |
| Audio/Native และ Recording/Native | Media Foundation AAC, H.264, MP4 และการตรวจสื่อ | P11 เทียบ NativeAac, NativeAvMux, NativeAvSync และ Recovery ตรวจข้อจำกัดขนาดภาพและแทร็ก |
| Recording/DulukaEngine.Recording/CaptureSession.vb | อ้างอิง FFmpegBackend, LiveMux และ WAV sidecar | แยกออกจาก runtime ใหม่ ใช้เฉพาะพฤติกรรมอ้างอิง |

## หลักฐาน P7

- Rust 1.100.1 บน Windows x64 MSVC ผ่าน fmt, Release build ปกติ และ Release tests แบบ mock 6/6 โดยเปิด -Dwarnings
- Audio 3 รายการ รัน AudioPcm16.Convert เดิมในหน่วยความจำแล้วเทียบผล Rust สองชุด ได้ [-32767,32767,-16384,16384,0,32767] และ [0,2,0,0] ตรงกัน กำหนดให้เฟรมไม่ครบหรือจำนวนช่องเป็นศูนย์คืน error แทนการตัดข้อมูล
- Video 3 รายการ ทดสอบรุ่น API, ขนาดและเวอร์ชัน C ABI, LUID ทั้งสองส่วน, การปฏิเสธปิดเมื่อมีข้อมูลค้าง และการคืนหมายเลข texture จำลอง 100 รอบ
- NvEncodeAPI.vb เดิมอ้างอิง SDK 13.0 / nv-codec-headers n13.0.19.0 และปรับตาม driver ส่วนใหม่กำหนด API 13.0 เป็นเพดานและขั้นต่ำชั่วคราว ค่า packed 0xd0 ให้ 13 ถ้าต่ำกว่าปฏิเสธ หากสูงกว่ายังคง 13 ยังไม่ได้ยืนยัน header SDK จริงหรือความเข้ากันได้กับ driver
- ไม่ได้รันชุดอัดเดิม ไม่ได้เปิดจอหรืออุปกรณ์เสียง ไม่มีหลักฐานการเข้ารหัสจริงใน P7 งานถัดไป P8 RecordingSession และ Clock
