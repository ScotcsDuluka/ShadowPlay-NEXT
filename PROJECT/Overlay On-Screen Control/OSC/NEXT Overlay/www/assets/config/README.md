# NEXT Overlay — config ของแอป

`config.json` ที่นี่คือไฟล์ที่ UI ใหม่ (`..\..\..\osc`) อ่านตอนบูตที่ `../www/assets/config/config.json`
ถ้าไม่มีไฟล์นี้หน้าจะ error ตั้งแต่เริ่ม

โครงมาจาก config ของ NVIDIA App 11.0.5.420 แต่ค่าทั้งหมดเป็นของ ShadowPlay NEXT:

- ปิด endpoint ของ NVIDIA ทุกตัว (login, telemetry, remote config, survey, otel, localized config, driver, GeForce services) เป็นสตริงว่าง
- ปิด feature ที่ผูกกับบริการออนไลน์ของ NVIDIA (action cards, gAssist, login info, ops, driver, surround, workstation ฯลฯ)
- ปิด `consoleLogging`, `remoteLogging` และ `exception` reporting

ค่าที่ยังส่งผลต่อ overlay: `optionalPluginTimeout`, `searchConfig`, `scan` และชื่อ/เวอร์ชันใน `build`

ไฟล์ใน `osc\` เป็น bundle ของ NVIDIA ห้ามแก้ ส่วนไฟล์ใน `www\` และ `shims\` เป็นของโปรเจกต์นี้
