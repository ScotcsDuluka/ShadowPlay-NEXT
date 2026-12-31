# Duluka Capture · P10

Cargo workspace สำหรับไลบรารี Rust และ C++17 แยกจาก NEXT Capture ตัว Controller และ Close Project เปิดใช้ DXGI และ NVENC ด้วย feature nvenc เฉพาะเมื่อเลือก build

## ทดสอบที่ราก workspace

ใช้ Rust x86_64-pc-windows-msvc และ MSVC C++ Build Tools โดย cc crate ตรวจหา compiler

    cargo fmt --all -- --check
    cargo test --workspace --release --locked --offline --features mock-nvenc
    cargo build --workspace --release --locked --offline

Offline ต้องมี dependency ตาม Cargo.lock ในแคช รุ่นปกติไม่ลิงก์ mock โปรแกรมทดสอบใช้เลขจำลองแทน GPU texture เท่านั้น

ตรวจ header ด้วย feature nvenc-headers ใช้ header ใน native/nvidia/sdk13 โดยปริยาย หรือชี้ DULUKA_NVENC_INCLUDE ไปยัง header 13.0 ที่ต้องการตรวจ

[รายงาน P8](../NEXT%20Capture/Architecture/P8/README.md) · [รายงาน P7](../NEXT%20Capture/Architecture/P7/README.md) · [รายการฐานเดิม](tests/legacy-baseline.csv)

## [P9 · NVENC และ DXGI](../NEXT%20Capture/Architecture/P9/README.md)

    cargo test --workspace --release --offline --locked --all-features
    cargo build --workspace --release --offline --locked --features nvenc

สองคำสั่งต่อไปนี้ใช้ NVIDIA จริง เฉพาะข้อมูลสังเคราะห์และ metadata จอ

    cargo test -p duluka-video --features nvenc --release --offline --locked native_cleanup_and_reopen -- --ignored
    cargo run -p duluka-video --features nvenc --release --offline --locked --example synthetic

นำ [nvEncodeAPI.h รุ่น n13.0.19.0](https://github.com/FFmpeg/nv-codec-headers/blob/n13.0.19.0/include/ffnvcodec/nvEncodeAPI.h) มาใช้โดยคงประกาศสิทธิ์ของ NVIDIA ในไฟล์ไว้ SHA-256 4FE4094541EF0F8A13249D97A8692DC5F835A6E9DD42EEADB3E2F7321D54DC7E ใช้ DLL ของไดรเวอร์ NVIDIA จาก System32 โดยตรง ไม่มีการลิงก์หรือเรียก FFmpeg

## [P10 · WASAPI และ Audio Sync](../NEXT%20Capture/Architecture/P10/README.md)

    cargo test --release --locked --offline -p duluka-audio

ทดสอบด้วย Source จำลองเท่านั้น Audio<Wasapi> สำหรับงานจริงต้องเปิดเมื่อได้รับอนุญาตให้เก็บเสียงจาก endpoint ที่ผู้ใช้เลือกแล้ว เรียก poll บนเธรด MTA เดิมเป็นประจำ อ่านทีละแทร็กจนได้ None และเรียก stop ก่อนปล่อยทรัพยากรของ session


## P12 — isolated Rust IPC worker

See [P12 integration and synthetic acceptance](../NEXT%20Capture/Architecture/P12/README.md).
The new control-only worker is opt-in for the isolated TEST installation. It does not enable actual screen or audio capture. Build the executable with cargo build -p duluka-control --features worker --release --offline --locked.
