> บันทึก P0–P5 ก่อนปรับแผน ใช้อ้างอิงผลเดิมเท่านั้น ดู [Roadmap ปัจจุบัน](../05-Roadmap.md) สำหรับ P6 เป็นต้นไป

[Architecture](../README.md) · [Roadmap](../05-Roadmap.md) · [เกณฑ์ R01–R06](../P0/Acceptance.md)

# P1 · Runtime, Configuration และ Logging

**27 ธันวาคม 2026 · Windows x64 · ผ่าน R01–R06 ใน TEST sandbox**  
NEXT Capture เปิดเป็นโปรเซสเดี่ยวได้ โหลดและรักษา Config เขียน Log และคืนสิทธิ์เมื่อปิด ยังไม่มีคำสั่งอัดหรือการเปิดอุปกรณ์ การเห็น `Ready` กับ `canStart: false` เป็นผลที่ตั้งใจไว้สำหรับ P1

## รันและตรวจซ้ำ

ใช้ PowerShell ใน `Production\PROJECT\NEXT Capture` โหมด `--check` เริ่ม Runtime จริง ตรวจการตั้งค่า พิมพ์ JSON หนึ่งรายการและปิดทันที การเปิดครั้งแรกจะสร้างข้อมูลใน sandbox แม้ใช้โหมดนี้

```powershell
cargo build --release --locked
$previous = $env:SHADOWPLAY_NEXT_DATA
try {
    $env:SHADOWPLAY_NEXT_DATA = Join-Path ([IO.Path]::GetTempPath()) ("next-capture-" + [guid]::NewGuid())
    & '.\target\release\NEXT-Capture.exe' --check
} finally {
    $env:SHADOWPLAY_NEXT_DATA = $previous
}
```

เมื่อต้องการเปิดค้างใน console ให้เอา `--check` ออกแล้วใช้ Ctrl+C หรือ Ctrl+Break เพื่อปิดตามปกติ การระบุพาธ sandbox แยกเฉพาะข้อมูล สิทธิ์ instance ยังผูกกับ channel, ผู้ใช้และ Windows session ดังนั้นต้องรันชุดทดสอบอัตโนมัติแยกเวลาจากการเปิด TEST ทิ้งไว้

| รหัสออก | ความหมาย |
|---|---|
| 0 | Runtime พร้อมและปิดสำเร็จ |
| 1 | เริ่มหรือปิดไม่สำเร็จ ดูรหัสสั้นบน stderr เช่น invalid_data_root, unsafe_path หรือ log_unavailable |
| 2 | Runtime เปิดแบบ Degraded ให้ตรวจ reason เช่น config_invalid, unsupported_config_version, config_unwritable หรือ journal_pending |
| 3 | มีเจ้าของ instance แล้ว ตัวที่สองออกโดยไม่สร้างข้อมูล |

โปรแกรมจาก Cargo อยู่ใน DEV หากวางใน `<ชื่อที่ลงท้ายด้วย -TEST>\NEXT Capture\` จะใช้ TEST การกำหนดชุด Product ยึดตาม [กติกา P0](../P0/Acceptance.md) ข้อมูลอยู่ใต้ `<sandbox>\Local\<ชุดติดตั้ง>\NEXT Capture\Sessions\<windowsSessionId>\` เมื่อไม่ระบุ sandbox จะใช้ LocalAppData ของผู้ใช้ ฟิลด์ windowsSessionId เป็นรหัส Windows แยกจาก sessionId ของ Engine ในอนาคต

## ซอร์สที่ส่งต่อ

| จุดเริ่มอ่าน | สิ่งที่รับผิดชอบ |
|---|---|
| [Cargo.toml](../../Cargo.toml) และ [Cargo.lock](../../Cargo.lock) | Rust 2021, Serde, tracing, windows-sys และ dependency ที่ตรึงไว้ |
| [main.rs](../../src/main.rs) · [lib.rs](../../src/lib.rs) | จุดเข้าโปรแกรมและ Runtime, รายงานสถานะ, เปลี่ยน Config ภายในโปรเซสและปิดตามลำดับ |
| [platform.rs](../../src/platform.rs) · [paths.rs](../../src/paths.rs) | SID, Windows session, named mutex, การแบ่งชุดข้อมูลและการตรวจลิงก์ |
| [config.rs](../../src/config.rs) | ตรวจชนิดข้อมูล, schema, revision, โฟลเดอร์ปลายทางและนโยบาย Synthetic เขียนลงไฟล์ชั่วคราวในที่เดียวกันก่อนแทนที่ |
| [diagnostics.rs](../../src/diagnostics.rs) | บันทึกเวลา UTC, runtime ID และรหัสเหตุการณ์ หมุนเฉพาะ capture.log และสำเนาย้อนหลัง 4 ไฟล์ |
| [standalone.rs](../../tests/standalone.rs) | เปิดโปรเซสจริงในโฟลเดอร์ TEST ชั่วคราวและตรวจไฟล์หลังปิด |

## หลักฐานการตรวจรับ

ตรวจด้วย rustc 1.100.1, target x86_64-pc-windows-msvc ใช้ `cargo fmt --all -- --check`, `cargo test --release --locked --offline --all-targets` และ `cargo build --release --locked --offline` โดยตั้ง `RUSTFLAGS=-Dwarnings` สำหรับ Release ผลรวม **Unit 4 ผ่าน และ Integration 7 ผ่าน ไม่มีข้อผิดพลาดหรือข้ามการทดสอบ** โหมด offline อาศัย dependency ที่ดาวน์โหลดมาแล้ว เครื่องนี้ไม่มี Clippy จึงไม่ได้รันการตรวจด้วย Clippy

| รหัส | สิ่งที่ตรวจได้ |
|---|---|
| R01 | เปิดครั้งแรกใน TEST ได้ revision 1 ตรงกับค่าเริ่มต้น ปิดเสียงทั้งสองทาง ไม่มีไฟล์บันทึก ไม่มีการเรียก Engine |
| R02 | ตัวที่สองได้รับ already_running และไม่สร้างโฟลเดอร์ของตัวเอง ทดสอบทั้งระหว่างโปรเซสและแบบเปิด console ค้าง |
| R03 | ปิดและเปิดใหม่ได้ runtimeId ใหม่ ค่าเดิมคงอยู่ ทดสอบ Ctrl+C แยกใน Debug พบ shutdown พร้อมเหตุผล normal ใน Log |
| R04 | ไฟล์เสีย, คีย์ซ้ำ, รุ่นใหม่, revision ผิด, ขนาดเกินและค่าที่เปิดเสียงถูกปฏิเสธโดยเก็บต้นฉบับ การแทนที่ไฟล์ที่ถูกล็อกไม่ทำ revision เพิ่ม ตรวจเพิ่มโดยปฏิเสธสิทธิ์สร้างไฟล์เฉพาะโฟลเดอร์ทดสอบชั่วคราว ได้ config_unwritable แล้วกลับ Ready หลังคืนสิทธิ์ |
| R05 | ปฏิเสธพาธแบบ relative, junction ที่รากและใน Logs รวมทั้งการเขียนผ่าน hard link ตรวจชื่ออุปกรณ์ต้องห้ามและเส้นทางออกนอกโฟลเดอร์ |
| R06 | หมุน Log ทั้งแบบลดเพดานและขนาด 4 MiB จริง ทดสอบข้อผิดพลาด ERROR_DISK_FULL ผ่านตัวจำลอง ตรวจว่าข้อมูลทดสอบส่วนตัวและ argument ที่ไม่รู้จักไม่ปรากฏใน Log |

Release ที่ตรวจตรงกับสำเนาใน `Build/Build-Validation/NEXT-Capture-P1-20261227-109650/Release-TEST/NEXT Capture/NEXT Capture.exe` ขนาด 450,560 ไบต์ SHA-256 `300274CF73A552D38A198291A0DE5BF5EF1815D77C29D678CF04D0385A1D9F22` ไม่มีการติดตั้งหรือ Deploy

## ขอบเขตที่เหลือ

P1 รักษาไฟล์ Journal ที่พบและรายงาน Degraded ระบบยังไม่ตัดสินว่า Engine เดิมจบหรือไม่ P2 จะเพิ่ม Session Manager และ State Machine ส่วน Named Pipe กับ CLI ควบคุมงานอยู่ P3 ไม่มีการทดสอบ Desktop, เกม, เสียงจริง หรือการสร้าง MP4 ใน P1
