# P9 · DXGI และ NVIDIA NVENC H.264

[วิธีรัน](../../../Duluka%20Capture/README.md) · [DXGI](../../../Duluka%20Capture/crates/video/src/pipeline/desktop.rs) · [Rust](../../../Duluka%20Capture/crates/video/src/pipeline.rs) · [C++](../../../Duluka%20Capture/native/nvidia/encoder.cpp)

## เส้นทางที่เพิ่ม

ตรวจ Monitor ID, LUID, Output, rotation และขนาดก่อน DuplicateOutput และเมื่อกู้ใหม่ รับเฉพาะ BGRA8 ขนาดเท่ากับพื้นผิวปลายทางในอุปกรณ์เดียว ตรวจ generation และ QPC ผ่าน P8 ใช้ CopyResource บน GPU แล้วส่ง texture ผ่าน C ABI ให้ NVENC แบบ synchronous 30 FPS ไม่มี B-frame ส่ง Annex B กลับบัฟเฟอร์ Rust ตรวจ PTS ก่อนคืน packet เมื่อปิดให้ส่ง EOS และคืนทรัพยากร

เมื่อ DXGI_ERROR_ACCESS_LOST ให้สร้าง duplication ใหม่ที่จอเดิมได้ไม่เกินสองเหตุการณ์ต่อ session หากสร้างไม่ได้ให้ส่งข้อผิดพลาด คง Encoder และ timeline เดิมเมื่อสำเร็จ ไม่มีการสลับไปจออื่น WGC หรือ Exclusive

## ผล Release

- fmt และ build เปิด nvenc ผ่าน ทดสอบ 13 รายการผ่าน แล้วเปิดทดสอบฮาร์ดแวร์แยกอีก 1 รายการผ่าน
- ไดรเวอร์ 582.78 DXGI รายงาน 4 NVIDIA LUID ขณะที่ nvidia-smi แสดง GTX 1080 Ti และ GTX 1060 6GB สองรายการ จึงนับผลตาม LUID เท่านั้น
- ภาพสังเคราะห์ 640×360 ผ่าน GPU CopyResource และ NVENC จริง 60 packet ต่อ LUID รวม 240 packet ตรวจ PTS ทุก packet และ SPS/PPS/IDR แรก ได้ 6,126 ไบต์ต่อชุด
- ทดสอบ LUID ผิดและบังคับบัฟเฟอร์เล็กหลัง lock แล้วปิดและเปิดใหม่ได้ สลับ generation จำลองโดยรักษา session และ encoder เดิม การหยุดระหว่างรอ texture ทดสอบด้วย mock เท่านั้น
- อ่าน metadata 3 จอ ผ่าน 1680×1050 และ 1280×800 ปฏิเสธ 1080×1920 ที่หมุน 90 องศา

## ขอบเขตการตรวจรับ

ยังไม่เปิด Desktop ผ่าน NEXT Capture รอ P13 ตรวจเฟรมจากฉากที่อนุญาตและการกู้ DXGI จริง ยังไม่รองรับหมุนภาพ ปรับขนาด ข้าม GPU หรือ HDR ไม่ได้ถอดรหัสหรือสร้าง MP4 และยังไม่ทดสอบเสียง ผลนี้ไม่ใช่การรับรองการอัดจริง
