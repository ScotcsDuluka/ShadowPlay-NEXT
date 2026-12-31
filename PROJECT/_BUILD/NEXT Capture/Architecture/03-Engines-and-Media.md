# 03 · Duluka Capture และผลการอัด

[ภาพรวม](README.md) · [วงจรงาน](02-Session-Lifecycle.md) · [แผน Port](07-Duluka-Port.md)

## โครงสร้างเป้าหมาย Rust + C++

แยก NEXT Capture และ Duluka Capture เป็นโปรเจกต์ข้างกันใน PROJECT โครงสร้างนี้เป็นแผนสำหรับ P6–P12

| พื้นที่ | ภาษา | ขอบเขต |
|---|---|---|
| NEXT Capture/src | Rust | Controller, config, plan, job, CLI และ IPC client |
| Duluka Capture/crates/core, session, ipc | Rust | คำสั่ง ภาวะงาน RecordingSession นาฬิกา และ IPC server |
| crates/video | Rust | DXGI, D3D11, WGC ผ่าน windows-rs, Frame Router, Composition และตัวเรียก Encoder ที่ห่อ FFI |
| crates/audio | Rust | WASAPI, PCM, timestamp และการซิงก์ |
| crates/media, recovery | Rust | Native AAC, MP4, การตรวจสื่อและกู้คืน ใช้ Windows Media Foundation ตามความเหมาะสม |
| native/common | C ABI | ประกาศชนิดข้อมูลและรหัสผลร่วมระหว่าง Rust กับ C++ |
| native/nvidia | C++ | จัดการทรัพยากรของ NVENC SDK รับ texture และส่ง packet กลับ |
| native/intel, native/amd | C++ ภายหลัง | ตัวเชื่อม Quick Sync และ AMF เมื่อเริ่มรองรับ |
| tests | ชุดทดสอบ | เทียบผลกับฐานเดิม ทดสอบ ABI, session และสื่อปลายทาง |

## ขอบเขต C ABI ภายใน Duluka

- Rust ถือ D3D11 device และ texture ตรวจ LUID ให้ตรงกับแผนก่อนส่งเข้า C++ ส่ง texture บน GPU โดยตรงเมื่อรองรับ หลีกเลี่ยงการอ่านภาพกลับ CPU หากไม่รองรับให้รายงานเหตุผลตามนโยบาย
- แยกอายุของ handle, texture และ packet กำหนดเวอร์ชัน ABI ขนาดโครงสร้างและชนิดตัวเลขความกว้างคงที่ ใช้ opaque handle ไม่ส่งชนิดภายใน Rust หรือ STL ข้ามขอบเขต
- ให้ Rust เก็บ reference ของ texture จน C++ ยืนยันว่า NVENC ใช้เสร็จ ระหว่างนั้นห้ามเขียนทับหรือคืนเข้าพูล ผู้จัดสรร packet ต้องเป็นผู้คืนผ่านฟังก์ชันที่คู่กัน
- C++ ส่งผลและข้อผิดพลาดเป็นรหัสพร้อมข้อมูลวินิจฉัย ห้าม exception หรือ panic ข้าม ABI ฝั่ง Rust กำหนดลำดับการเรียกและรับผิดชอบการตัดสินสถานะทั้งหมด
- เมื่อ Stop ให้หยุดส่งเฟรม ระบาย packet ที่ค้าง รอคืนทรัพยากร แล้วปิด encoder ก่อนปล่อย device ทดสอบทั้งเส้นทางสำเร็จและการล้มระหว่างสร้างหรือหยุด

## สัญญาระหว่าง Controller กับ Engine

NEXT Capture ส่งแผนที่ตรึง revision พร้อม jobId และ requestId ไปยัง Duluka Capture ผ่าน Adapter รับการตอบรับพร้อม sessionId ความคืบหน้า ค่าที่ใช้จริง ข้อผิดพลาดและผลสุดท้าย แยกการรับคำสั่งออกจากการได้เฟรมแรก ผูก Stop และการสอบถามสถานะกับงานเดิมเสมอ

Duluka เป็นเจ้าของ RecordingSession เดียวต่อการอัด หนึ่งนาฬิกา QPC และเส้นเวลา PTS ร่วม หนึ่งพื้นผิวผลลัพธ์ หนึ่งตัวเข้ารหัสวิดีโอ และหนึ่ง MP4 muxer ข้อมูลภาพ เสียงและ packet อยู่ภายใน Engine ผ่าน Container เฉพาะคำสั่ง ข้อมูลสถานะและผล

## เส้นทาง Native รอบ NVIDIA

1. ตรวจ Monitor ID, Adapter LUID, Output Index, การหมุนและขนาดอีกครั้งก่อนสร้างอุปกรณ์ ยืนยัน LUID ที่ NVENC ใช้จริง หากข้าม GPU ต้องมีหลักฐานว่าถ่ายโอนเฟรมได้
2. Video Source Manager ใช้ DXGI สำหรับ Desktop ก่อน เปิด WGC หรือ Exclusive เฉพาะทางที่ตรวจผ่านแล้ว เลือก API แยกจาก Encoder ห้ามเปลี่ยนจอเอง
3. Frame Router ตรวจ generation และเวลา ตัดเฟรมเก่าออก Composition Surface รักษาขนาด รูปแบบและสี เมื่อแหล่งภาพหายให้สร้างใหม่ที่เป้าหมายเดิมในเวลาจำกัด ใช้ fallback เฉพาะที่อนุญาตและได้เฟรมจริง คง session และเส้นเวลาเดิม
4. Encoder Manager ส่งภาพเข้า NVIDIA NVENC H.264 แล้วส่ง packet ให้ muxer ผ่าน Encoded Packet Sink เลื่อน Intel Quick Sync, AMD AMF และ Software ไว้ภายหลัง
5. Audio Manager รับเสียงระบบและไมค์ผ่าน WASAPI ตามที่เปิดไว้ ผูกเวลาแต่ละแทร็กกับนาฬิการ่วม เข้ารหัส AAC แบบ Native ตรวจ drift และรายงานกรณีอุปกรณ์หาย ห้ามเปิดอินพุตที่ไม่ได้เลือก
6. Stop หยุดรับข้อมูล ระบายภาพและเสียง ปิด Native MP4 Muxer จากนั้นตรวจไฟล์และเผยแพร่ผล เก็บไฟล์ที่กู้ได้แยกจากไฟล์สมบูรณ์ ห้ามเรียก FFmpeg หรือ AudioSidecar ในเส้นทางนี้

## เกณฑ์ผลลัพธ์

| ผล | หลักฐาน |
|---|---|
| Saved | ไฟล์ปลายทางผูกกับงาน เปิดอ่านและถอดรหัสได้ เฟรมจริง เวลาและแทร็กตรงกับแผน ตรวจ A/V sync ผ่านเกณฑ์ที่กำหนดก่อนทดสอบ |
| Partial | กู้สื่อที่อ่านได้บางส่วน ระบุช่วงหรือแทร็กที่ขาด |
| Failed / Cancelled | ยืนยันความล้มเหลวหรือการยกเลิกก่อนมีสื่อ พร้อมเหตุผล |
| Unverified | ยังตรวจสื่อไม่ได้ ห้ามรายงาน Saved |

Unknown เป็นสถานะระหว่างตรวจงานที่ขาดการติดต่อ ห้ามเริ่มซ้ำ การจบโปรเซสด้วยรหัส 0 การมีไฟล์ หรือเฟรมดำทดแทนอย่างเดียวใช้ยืนยันความสำเร็จไม่ได้ ดู [การกู้คืน](02-Session-Lifecycle.md)

[หลักฐานเดิม](07-Duluka-Port.md) ใช้กำหนดลำดับ Port ต้องตรวจเส้นทางใหม่อีกครั้ง โดยเฉพาะ AAC, mux และการถอดรหัสที่เคยพึ่งเครื่องมือภายนอก
