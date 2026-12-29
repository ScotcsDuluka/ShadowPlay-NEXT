# NEXT Capture · สถาปัตยกรรมระบบควบคุมการอัด

**ฉบับแก้ไข 28 ธันวาคม 2026 ตามข้อกำหนดเจ้าของโครงการ** · [Roadmap P0–P15](05-Roadmap.md) · [แผนภาพ](06-Diagrams.md)

เป้าหมายแรกคือให้ NEXT Capture สั่ง Duluka Capture อัดด้วย NVIDIA NVENC พร้อมเสียง WASAPI และได้ MP4 ที่ตรวจสอบได้ ผู้ใช้ตั้งค่าและกดสั่งงานจากหน้า **NEXT Overlay** เมื่อเชื่อม UI ใน P15 ระหว่างพัฒนาให้ทดสอบผ่าน CLI ได้

| ส่วน | หน้าที่และข้อมูลที่รับผิดชอบ |
|---|---|
| NEXT Overlay | หน้า UI แสดงตัวเลือก ค่าที่ใช้จริง สถานะ เวลา และผล รับการกด Start / Stop |
| NEXT Helper หรือ NEXT Backend | รับและส่งคำสั่งหรือเหตุการณ์ตามช่องทางของระบบ รวมถึง hotkey เมื่อรองรับ |
| NEXT Container | ศูนย์กลางข้อมูลและการติดต่อระหว่างระบบ ส่งต่อคำสั่ง รวบรวมและกระจายสถานะ |
| NEXT Capture | ควบคุม Capture Engine ทุกตัว เก็บค่าผู้ใช้ เลือก Engine ตรวจแผน ติดตามงานและประวัติ |
| Duluka Capture | อัดจริงใน RecordingSession เดียว จัดการภาพ เสียง เวลา การเข้ารหัส MP4 และผลตรวจไฟล์ |

**เส้นทางหลัก** NEXT Overlay / Helper / Backend ↔ NEXT Container ↔ NEXT Capture ↔ Duluka Capture

**ทางเลือก** ไคลเอนต์ที่ได้รับอนุญาตติดต่อ NEXT Capture โดยตรงได้ โดยยังคงช่อง NEXT Capture ↔ NEXT Container สำหรับแลกเปลี่ยนข้อมูลและสถานะ ใช้เส้นทางเดียวต่อคำสั่ง

## ข้อตกลง Rust + C++ · 28 ธันวาคม 2026

เจ้าของโครงการเลือก Rust สำหรับ NEXT Capture และแกน Duluka เพื่อใช้เครื่องมือร่วมกับฐาน P0–P5 และจำกัด C++ ไว้ที่ SDK ของผู้ผลิต GPU เท่านั้น เริ่มจาก NVIDIA NVENC ก่อน

**NEXT Capture (Rust) ↔ IPC ↔ Duluka Capture (Rust) ↔ C ABI ภายในโปรเซส ↔ NVIDIA NVENC (C++)**

ระบบใหม่ไม่ต้องติดตั้ง .NET Runtime การ Port จึงย้ายพฤติกรรม อัลกอริทึมและกรณีทดสอบจาก VB.NET / C# โดยเขียนส่วนที่เกี่ยวข้องในภาษาเป้าหมาย ต้องตรวจผลเทียบกับของเดิมอีกครั้ง ข้อตกลงนี้ครอบคลุมสองระบบ Capture เท่านั้น NEXT Overlay ยังคงเป็นหน้า UI และ NEXT Container เป็นศูนย์กลางข้อมูลและการสื่อสาร

## สถานะล่าสุด · 29 ธันวาคม 2026

[P14](P14/README.md) ผ่าน HTTP และการเปิด Gateway ใหม่ระหว่างงานใน TEST · [P15](P15/README.md) เปิดสคริปต์ Overlay ใหม่ระหว่างงาน รับเวลาเดิมและผล MP4 ที่ตรวจแล้วผ่าน Helper และ Backend สำเร็จด้วยภาพสังเคราะห์ ดูรายการค้างใน [Roadmap](05-Roadmap.md) ก่อนเปิดใช้จริง

## เอกสารที่ใช้พัฒนาต่อ

1. [NEXT Capture และค่าผู้ใช้](01-NEXT-Capture.md) · [วงจรงานและการกู้คืน](02-Session-Lifecycle.md)
2. [Duluka Native และเกณฑ์ผลลัพธ์](03-Engines-and-Media.md) · [หลักฐานและแผน Port](07-Duluka-Port.md)
3. [การเชื่อม Container และหน้า UI](04-Integration.md) · [แผนภาพ](06-Diagrams.md) · [งานและเกณฑ์ผ่าน](05-Roadmap.md)

## ผลต่อระบบเดิมและการทดสอบถอยหลัง

เปลี่ยนลำดับเพราะต้องพิสูจน์เส้นทาง NVIDIA ของ Duluka ก่อน Engine อื่น คง [สัญญา RecordingSession เดียว](../../../docs/architecture/SESSION-CENTRIC-RECORDING-CONTRACT.md) และแยกซอร์สเดิมใน Close Project ออกจากระบบใหม่ ใช้โค้ดและชุดทดสอบที่ผ่านการตรวจแล้วตามแผน Port

ผลย้อนหลัง P6–P10 · [P6 Controller](P6/README.md) ผ่าน 35/35 รายการ รวมการทดสอบ Adapter จำลองและ config เดิม ระบบใหม่เลือก Duluka / NVENC เป็นค่าเริ่มต้น ส่วนค่าที่มีอยู่ยังคงเดิม ยังไม่เปิด Start จนกว่า Engine จริงจะพร้อม [P7](P7/README.md) สร้าง workspace และทดสอบ C ABI จำลองผ่าน 6/6 [P8](P8/README.md) เพิ่ม RecordingSession และ Clock ผ่าน 12/12 [P9](P9/README.md) ผ่าน NVENC ด้วยภาพสังเคราะห์ รอทดสอบ DXGI จริงใน P13 [P10](P10/README.md) ทดสอบเสียงจำลองผ่าน ถัดไป P11 Native AAC และ MP4

เอกสาร P0–P5 ใช้อ้างอิงย้อนหลัง เมื่อข้อกำหนดขัดกันให้ใช้บท 01–07 ฉบับนี้ เลื่อน FFmpeg Standalone, OBS และ Engine อื่นออกจากรอบแรก ไม่มี FFmpeg ในเส้นทางอัดของ Duluka
