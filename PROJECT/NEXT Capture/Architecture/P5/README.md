> บันทึก P0–P5 ก่อนปรับแผน ใช้อ้างอิงผลเดิมเท่านั้น ดู [Roadmap ปัจจุบัน](../05-Roadmap.md) สำหรับ P6 เป็นต้นไป

# P5 · Hardware Discovery และ Capture Plan

28 ธันวาคม 2026 · [Hardware](../../src/hardware.rs) · [Plan](../../src/plan.rs)

## ตรวจข้อมูลจาก CLI

ใช้ PowerShell ที่โฟลเดอร์ NEXT Capture หลัง build Release

    $cli = './target/release/NEXT-Capture-CLI.exe'
    $hw = & $cli hardware | ConvertFrom-Json
    $hw.displays | ForEach-Object { $_ | ConvertTo-Json -Compress | & $cli check-display }

CLI อ่าน DXGI, GDI, Core Audio และรายการ H.264 ของ Media Foundation โดยไม่เปิดสตรีม ค่า null หมายถึงอ่านไม่ได้ รายการว่างหมายถึงไม่พบ ผลมีรหัสอุปกรณ์ส่วนตัว ควรตัดออกก่อนแชร์

ตรวจซ้ำด้วย Monitor ID, LUID, Output Index, ขนาดและการหมุน ปฏิเสธเมื่อจอหาย ซ้ำ หรือเปลี่ยน ไม่มีการเลือกจออื่นแทน Synthetic ไม่เรียกตรวจจอ

## ดูแผนเมื่อเปิด Runtime แล้ว

    & $cli plan
    & $cli plan Manual h264_qsv
    & $cli plan Auto h264_nvenc libx264

PreviewPlan อ่าน config และ revision ปัจจุบัน ตรวจพื้นที่ว่างสำหรับผู้ใช้และทดลองสร้างแล้วลบไฟล์ชั่วคราวใน Output ที่ตรึงไว้ ใช้ 16 MiB เป็นเกณฑ์เบื้องต้นเฉพาะ marker-30 ไม่รับประกันพื้นที่ตลอดการอัด

ค่าเริ่มต้น Auto อนุญาตเฉพาะ libx264 เลือกตามลำดับที่ระบุเท่านั้น Manual รับหนึ่งชื่อ นโยบายใช้เฉพาะคำขอดูแผน ไม่มีการเปลี่ยน config หรือสั่ง Start

P5 ยังไม่มีหลักฐานความเข้ากันได้จาก FFmpeg จึงคืน encoder_unverified หรือ no_verified_encoder พร้อม resolved และ actual เป็น null และ CLI exit 2 แม้ Windows พบ H.264 MFT ให้ P6 ส่งรายการที่ตรวจผ่านสำหรับโปรไฟล์นี้และตรวจซ้ำก่อน Start ส่วน actual ต้องมาจากการทำงานจริง

## ผลตรวจ S05

- พบ NVIDIA 4 ตัวและ Microsoft Basic Render Driver แยกกัน ตรวจจอซ้ำผ่าน 3/3 พบช่องเสียงเข้า 3 ออก 5 และ H.264 MFT ทั้ง hardware และ software
- จำลองหลาย GPU จอสลับ จอหาย LUID เปลี่ยน โหมดเปลี่ยน พื้นที่หมด เขียนไม่ได้ และเลือก software โดยไม่พึ่ง GPU ตรวจ CLI ผ่าน Named Pipe ด้วย
- cargo fmt --all -- --check ผ่าน ทดสอบ Release แบบ offline locked พร้อม -Dwarnings ผ่าน 24 unit และ 8 integration รวม 32/32 และ build Release ผ่าน ไม่มีการอัดภาพหรือเสียง
