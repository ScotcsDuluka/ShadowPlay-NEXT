# ส่งต่องานให้ Ajaw · NEXT Capture และ Duluka Capture · 28 ธันวาคม 2026

**เริ่มจาก P12 recovery ระหว่างงาน แล้วปิดรายการค้าง P13** อ่าน [Roadmap](05-Roadmap.md), [P12](P12/README.md), [P13](P13/README.md) และ [กติกาของ repo](../../../AGENTS.md) ก่อนแก้ไข ตรวจ working tree ก่อนเสมอ เพราะมีงานในเครื่องที่ยังไม่เข้า Git รวมถึงไฟล์ใหม่ในทั้งสองโปรเจกต์และสถานะ D keep เดิม ห้าม reset, clean หรือทับงานร่วม ถ้าใช้เครื่องอื่นต้องรับ working tree ด้วย ไฟล์ส่งต่อนี้ไม่รวมซอร์ส

## ขอบเขตที่ตกลง

- NEXT Overlay เป็นหน้า UI ส่วน NEXT Container เป็นศูนย์กลางข้อมูลและเส้นทางหลักของ Helper / Backend / UI เส้นทางตรงเป็นทางเลือก ใช้ requestId เดิม ห้ามส่ง Start ซ้ำสองทาง
- [NEXT Capture](../src/adapter.rs) เป็น Rust Controller ดูแล config, jobId, journal และ CLI ส่วน [Duluka Worker](../../Duluka%20Capture/crates/control/src/main.rs) เป็นเจ้าของ sessionId, QPC, ภาพ เสียง และ MP4 หนึ่ง session ต่อการอัด ใช้ Rust ยกเว้น Vendor SDK ผ่าน C++ / C ABI ไม่ใช้ FFmpeg หรือ .NET ใน Duluka ไม่แก้ Close Project
- Adapter P12 เปิดเฉพาะ TEST ผ่าน --synthetic-engine และ sandbox ใช้ Worker ข้าง executable ทำภาพสังเคราะห์ไม่มีเสียงเท่านั้น P13 ใช้ live harness แยกต่างหาก ไม่ได้เปิดการอัดจริงผ่าน UI หรือ production

## งานแรกที่ทำได้ทันทีโดยไม่เปิดอุปกรณ์

1. เพิ่มกรณีทดสอบ sandbox ใน [standalone.rs](../tests/standalone.rs) ให้ Controller หายระหว่าง LaunchIntent, Recording และ Stop โดยใช้ Worker สังเคราะห์ ตรวจ [Journal](../src/session/journal.rs), [Adapter](../src/adapter.rs) และ [transition](../src/session/transition.rs) เริ่มใหม่ด้วยข้อมูลเดิม ตรวจ jobId, sessionId, ตัวตน process และไฟล์ที่เกี่ยวข้อง ห้ามเริ่มงานซ้ำหรือควบคุมจาก PID อย่างเดียว หลักฐานไม่พอให้ Unknown และปิด Start ผลที่จบแล้วต้องเรียกซ้ำได้โดยไม่เปิด Worker
2. ตรวจ recovery ของไฟล์ค้าง แยกไฟล์ที่ finalize แล้วจากไฟล์ขาดท้าย ห้าม Saved หากไม่ผ่าน full decode และตรวจเวลา ตรวจชุดติดตั้งแยกจาก Close Project, .NET และ FFmpeg
3. ทดสอบจำลอง DXGI ACCESS_LOST โดยคง clock, encoder และ session เปลี่ยนเฉพาะ source generation ปฏิเสธ callback เก่าและจอผิด LUID จากนั้นตรวจฉากจริงเมื่อได้รับอนุญาต
4. P13 ยังขาดไมค์จริง การสลับโหมดและกู้แหล่งภาพจริง ต้องได้รับขอบเขตใหม่ที่ชัดเจนก่อนเปิดจอ เกม ไมค์ หรือ loopback การอนุญาตครั้งก่อนใช้กับรอบเดิมเท่านั้น คง audio/video origin ร่วมจากเฟรมแรก ตรวจ drift และเวลาจบต่างไม่เกิน 40 ms แยกผลตามอุปกรณ์ เก็บหลักฐานก่อนเปลี่ยนสถานะใน Roadmap
5. P14 Container และ P15 Overlay รอภายหลัง ยังไม่ deploy

## ผลตรวจซ้ำรอบส่งต่อ

- NEXT Capture ผ่าน 37 ปกติ + 1 hardware synthetic ผ่าน CLI จบ 60/60 เฟรม Stop 21/21 เฟรม เรียกคืนผลที่จบแล้วหลัง restart โดยไม่เปิด Worker จำนวนเฟรมตอน Stop ขึ้นกับจังหวะสั่ง
- Duluka ผ่าน 30 ปกติ + 5 แยกรัน รวมทั้งหมดสองโปรเจกต์ 73 รายการ fmt และ Release build ผ่าน เปิด -Dwarnings
- [MP4 สังเคราะห์รอบนี้](../../Duluka%20Capture/target/p11-17784/complete/recording.mp4) ถอดได้ 60 เฟรม AAC สองแทร็ก ต่าง 5.33 ms ไฟล์ใน target อาจหายหลัง clean
- ตัวตรวจไฟล์ P13 สองรายการต้องกำหนด NEXT_P13_TONE_FILE รอบแรกขาดตัวแปรนี้ รันซ้ำกับไฟล์เดิม Live-System-Audio-3-OriginFix ผ่าน 71 เฟรมและโทน 997 Hz ครบ 29/29 ช่วงทั้งสองช่อง ค่า 18.25 ms มาจากรายงาน P13 เดิม เฟรมมีช่วงเวลาแปรผัน ไม่รับรอง 30 FPS คงที่ ไม่มีการเปิดอุปกรณ์บันทึกจริงเพิ่มในรอบนี้

## รันซ้ำใน PowerShell จาก A:\ShadowPlay-NEXT

ใช้เฉพาะบนเครื่องทดสอบที่มี NVIDIA และไฟล์ทดสอบเดิม คำสั่งนี้ไม่เรียก LiveTest

    $env:RUSTFLAGS='-Dwarnings'
    Set-Location 'A:\ShadowPlay-NEXT\Production\PROJECT\Duluka Capture'
    cargo fmt --all -- --check
    cargo test --workspace --release --offline --locked --all-features
    $env:NEXT_P13_TONE_FILE=(Resolve-Path '../../Build/Build-Validation/NEXT-Capture-P13-20261228/Live-System-Audio-3-OriginFix/recording.mp4').Path
    cargo test --workspace --release --offline --locked --all-features -- --ignored --nocapture --test-threads=1
    cargo build --workspace --release --offline --locked --features nvenc
    cargo build -p duluka-control --features worker --release --offline --locked
    $env:NEXT_P12_WORKER=(Resolve-Path 'target/release/Duluka-Capture-Worker.exe').Path
    Set-Location '../NEXT Capture'
    cargo fmt --all -- --check
    cargo test --release --offline --locked --all-targets
    cargo build --release --offline --locked
    cargo test --release --offline --locked --test standalone p12_owned_worker_start_status_stop_result -- --ignored --nocapture

ก่อนรัน --ignored ตรวจรายการอีกครั้งหากมีการเพิ่ม test ใหม่ ถ้าขาด fixture ให้บันทึก skipped และอย่าเปิดไมค์หรือสร้าง live recording ทดแทน
