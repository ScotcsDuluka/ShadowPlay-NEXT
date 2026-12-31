> บันทึก P0–P5 ก่อนปรับแผน ใช้อ้างอิงผลเดิมเท่านั้น ดู [Roadmap ปัจจุบัน](../05-Roadmap.md) สำหรับ P6 เป็นต้นไป

# P3 · Standalone CLI และ Named Pipe

เปิด `NEXT-Capture.exe` ค้างไว้ใน console แล้วเรียก `NEXT-Capture-CLI.exe` จากอีก console ในชุดติดตั้งเดียวกัน ปิด Runtime ด้วย Ctrl+C ส่วน `--check` เปิดตรวจครั้งเดียวและไม่สร้าง Pipe

| คำสั่ง CLI | การใช้งาน |
|---|---|
| `health`, `status`, `capabilities` | อ่านความพร้อม Snapshot และ Engine |
| `config`, `set-output NAME` | อ่านการตั้งค่าหรือแก้ชื่อโฟลเดอร์ย่อยโดยตรวจ runtimeId และ revision |
| `start`, `stop JOB`, `result JOB` | สั่งงานตามสัญญา V1 ปัจจุบัน Start คืน engine_unavailable และไม่สร้างงาน |
| `events` | รับ Snapshot แรกแล้วติดตามการเปลี่ยนแปลง เมื่อหลุดให้เปิด events ใหม่เพื่อรับ Snapshot ล่าสุด |

ส่ง JSON ผ่าน Pipe เฉพาะเครื่อง แยก channel, Windows session และ SID ตรวจตัวตนทั้งสองฝั่ง จำกัด 8 connections ข้อความละ 64 KiB และคิว 128 เหตุการณ์ต่อผู้ติดตาม ใช้หนึ่งคำขอต่อการเชื่อมต่อ หากทั้ง 8 ช่องเต็มต้องรอช่องว่าง ยังไม่ได้แยกคิว Stop สำหรับ Engine จริง

ชุดทดสอบ [standalone](../../tests/standalone.rs) เปิด Runtime และ CLI ใน TEST sandbox ตรวจการอ่านพร้อมกัน การแก้ค่า Event การเชื่อมใหม่ และการปฏิเสธคำสั่งที่ยังไม่มี Engine ตรวจข้อความผิดรูปแบบและรุ่นผ่านตัวประมวลผลคำขอ ยังไม่ได้ทดสอบข้ามบัญชี Windows จริงหรือการล้นคิวด้วย client ช้า ไม่มีการอัดสื่อหรือ Deploy

[Roadmap](../05-Roadmap.md) · [IPC](../../src/ipc/mod.rs) · [CLI](../../src/cli.rs)
