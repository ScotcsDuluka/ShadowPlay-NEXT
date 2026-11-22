# osc/ — NVIDIA App overlay bundle (ported 2026-11-22)

## ที่มา

ไฟล์ทั้งหมดใน `osc/` (ยกเว้นไฟล์ที่ระบุด้านล่าง) คัดลอกมาจาก NVIDIA App ที่ติดตั้งบนเครื่องนี้:

- ต้นทาง: `C:\Program Files\NVIDIA Corporation\NVIDIA app\osc\` (build 16 Oct 2025, Angular 17 + webpack 5, `webpackChunkigo`)
- Header ประกาศสิทธิ์: `Copyright (c) 2018-2023, NVIDIA CORPORATION. All rights reserved.` — proprietary

## ไฟล์ที่เป็นของโปรเจคเรา (ไม่ใช่ของ NVIDIA)

| ไฟล์ | ที่มา |
|---|---|
| `cefquery-shim.js` | คัดลอกจาก UI เก่าของโปรเจค (osc-legacy) มาใช้เหมือนเดิม |
| `compat-polyfills.js` | เขียนใหม่สำหรับ port นี้ — เติม built-in ที่ CEF 73 ขาด |
| `launcher-language.json` | state ไฟล์ของโปรเจค (สร้างตอนรัน) |
| `osc/index.html` | ไฟล์ NVIDIA ที่แก้ 1 บรรทัด: แทรก `<script src="cefquery-shim.js">` + `<script src="compat-polyfills.js">` ก่อน module scripts |
| `transpile` output | bundle ถูก transpile ด้วย `Scripts/transpile-osc-next.mjs` (Babel target chrome 73) — ชื่อไฟล์คง hash เดิม |

## กฎการใช้ (ตามข้อตกลง OWNER 2026-10-03 / 2026-11-07 ใน .gitignore)

- **LOCAL ONLY — ห้าม push/commit ขึ้น remote ใด ๆ** เพราะเป็น payload ลิขสิทธิ์ NVIDIA
- `.gitignore` กันการ add ไฟล์ NVIDIA ในโฟลเดอร์นี้ไว้แล้ว
- UI เก่าของโปรเจคเก็บไว้ที่ `osc-legacy/` (ไม่ถูกเสิร์ฟ)
