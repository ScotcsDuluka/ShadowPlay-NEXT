> บันทึก P0–P5 ก่อนปรับแผน ใช้อ้างอิงผลเดิมเท่านั้น ดู [Roadmap ปัจจุบัน](../05-Roadmap.md) สำหรับ P6 เป็นต้นไป

# P4 · Test Engine และ Lifecycle Tests

28 ธันวาคม 2026 ผ่าน S04 ทั้ง 5 กรณีใน [engine.rs](../../src/session/tests/engine.rs) โดยใช้ SessionManager จริงกับนาฬิกาและ Engine จำลองเฉพาะชุดทดสอบ

- เริ่มปกติหรือช้าแล้วหยุดโดยไม่มีไฟล์ ได้ Unverified
- ล้มเหลวหรือยกเลิกก่อนเฟรมแรก แยกผลลัพธ์ตามเหตุ
- เมื่อ Start หรือ Stop ไม่ตอบ ตรวจสถานะ 4 ครั้งแล้วคง Unknown ปฏิเสธ Start ซ้ำ
- ปฏิเสธผลซ้ำ สลับลำดับ และผลจากงานก่อนหน้า
- คำขอพร้อมกันเปิด Engine ครั้งเดียว คิวจำลอง 32 ช่องเต็มยังรับ Stop ผ่านช่องสำรองได้ ยังไม่ได้ทดสอบโหลดจน Named Pipe จริงเต็ม

ไม่มีการจับภาพหรือสร้าง MP4 และไม่มีผล Saved จากการจำลอง

## ตรวจซ้ำด้วย PowerShell จากโฟลเดอร์ NEXT Capture

    $env:RUSTFLAGS='-Dwarnings'
    cargo fmt --all -- --check
    cargo test --offline --locked --release --all-targets
    cargo build --release --offline --locked

ผ่าน 21 unit tests และ 8 integration tests รวม 29 รายการ และ build Release ผ่าน
