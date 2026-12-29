# P6 · Rust Engine Controller

[Roadmap](../05-Roadmap.md) · [สัญญา Duluka](../03-Engines-and-Media.md)

## การเลือก Engine

ระบบที่ยังไม่มี config เริ่มด้วย engineId=duluka, encoder=nvenc, profile=h264, source=Synthetic และปิดเสียงทั้งสองทาง รุ่นนี้รับเฉพาะ Synthetic เพื่อทดสอบ Controller เท่านั้น ไม่มีการเปิดอุปกรณ์

ไฟล์ schemaVersion 1 ที่มี ffmpeg / marker-30 และไม่มี encoder ยังอ่านได้โดยไม่เขียนทับ การเลือกใหม่ผ่าน UpdateConfig ต้องตรงกับ runtimeId และ configRevision เดิม เพิ่ม revision และรักษา outputFolder ไว้ ค่าผิดคู่ถูกปฏิเสธ ไม่มี fallback ไป FFmpeg

เมื่อเปิด NEXT-Capture.exe แล้ว ใช้ NEXT-Capture-CLI.exe กับคำสั่งต่อไปนี้

| คำสั่ง | ผล |
|---|---|
| config / status / capabilities | ตรวจค่าเดิม ตัวเลือกที่รองรับและสถานะของ Adapter |
| select duluka nvenc | เปลี่ยนค่าถาวรเมื่อสั่งโดยตรง |
| plan | ดูแผนตาม config ปัจจุบัน ยังไม่มี encoder ที่ยืนยันได้ จึงได้ exit 2 |
| start | ตรวจ revision และความพร้อมก่อนรับงาน รุ่นนี้คืน engine_unavailable และไม่เขียน Journal |
| stop JOB / result JOB | ระบุ jobId ของ Controller การทดสอบวงจรที่มีงานใช้ Adapter จำลองเท่านั้น |

## การผูกงาน

Controller ตรึง config ของงานและออก jobId เมื่อยอมรับ Start ส่วน sessionId เป็น null จน Adapter แจ้งผ่าน bind_session การแจ้งซ้ำด้วยคู่เดิมไม่เปลี่ยน revision หากแจ้ง session อื่นให้ปฏิเสธ ต้องได้ Progress ก่อนยืนยัน Recording หาก Stop มาก่อนทราบ session ให้คงเจตนาหยุดและส่ง Stop ที่ผูกกับ session เมื่อได้รับการยืนยัน

Status, activeJob, plan และ Result ระบุ encoder ตาม config ที่เกี่ยวข้อง การจำลองไม่สร้างสื่อและไม่คืน Saved สัญญานี้ปรับส่วนเลือก Engine และรหัส session จาก P0

## ผลตรวจ

ผ่าน 26 unit และ 9 integration รวม 35 รายการ ทดสอบ config เดิมก่อนและหลังเลือกผ่าน CLI, restart, การแยก readiness ระหว่าง Engine, Stop ก่อนรับ session และ callback ผิดงาน ตรวจ cargo fmt และ build Release แบบ offline locked พร้อม -Dwarnings ผ่าน

ยังไม่มีโปรเซส Duluka หรือ NVENC จริง งาน C++ และ C ABI เริ่มใน P7 ส่วน IPC กับ Engine จริงอยู่ P12
