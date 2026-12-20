# NEXT Overlay harness

เปิด UI ใหม่ (`Overlay On-Screen Control\NEXT Overlay\osc`) ใน Edge โดยไม่ต้องมี CEF host หรือ backend จริง
ใช้ดูว่าหน้าเรียก method / คำสั่ง host อะไรบ้าง และ payload เป็นอย่างไร ก่อนเขียน adapter

ใช้ Node built-in อย่างเดียว ฟังเฉพาะ `127.0.0.1:8124` และไม่แก้ไฟล์ใดใน bundle (shim ถูกฉีดตอน serve `index.html`)

## ใช้

`START_HARNESS.cmd` เปิด UI เป็นหน้าต่างแบบแอป (ปิดหน้าต่างนั้นเมื่อดูเสร็จ server รันอยู่ในหน้าต่าง minimize ชื่อ "NEXT Overlay harness")

ในหน้าต่างกด **Ctrl+Alt+O** เพื่อสลับเปิด/ปิด overlay — harness จำลอง Alt+Z ด้วย push `overlayToggle` ตัวเดียวกับที่ backend เดิมใช้

```bat
START_HARNESS.cmd                       :: เปิด server (ถ้ายังไม่รัน) แล้วเปิด Edge เป็นหน้าต่างแอป
node capture.cjs --ms=12000             :: เปิดแบบไม่โชว์หน้าต่าง บันทึกผลลง out\ แล้วปิด Edge
```

`capture.cjs` จำลอง push ของ backend และบันทึกภาพระหว่างทางได้ เช่น เปิดเมนูหลังหน้าบูต 4 วินาที แล้วสลับปิดที่ 8 วินาที:

```bat
node capture.cjs --ms=11000 "--push=4000:ShareServer.RegisterWindowStateChangeNotifications:{\"windowMsg\":\"overlayToggle\"}" --shot=6500:open "--push=8000:ShareServer.RegisterWindowStateChangeNotifications:{\"windowMsg\":\"overlayToggle\"}" --shot=10500:closed
```

ผลใน `out\` (ถูก git ละเว้น): `screenshot.png`, `console.log`, `network.log`, `page.txt`, `calls.json` และ `calls.jsonl`

## ใช้กับ backend จริง (adapter)

`NEXT Overlay\backend` คือ backend จริงของ UI ใหม่ แปล IPC ไปเรียก route ของ backend เดิม (NEXT ShadowPlay) — harness ใช้ตัวเดียวกันได้:

```bat
node serve.cjs --port=8125 --adapter=59011
```

ที่อยู่ `http://127.0.0.1:8125/` จะแสดงค่าจริงจากเครื่อง (hotkey, ภาษา, โฟลเดอร์วิดีโอ, สถานะ record/IR) — เมนู Statistics และปุ่ม record ส่งคำสั่งจริงถึง backend เดิม
อย่าเปิดโหมดนี้ด้วย `--host=0.0.0.0`: ไม่มีรหัสผ่าน ใครก็สั่ง `EnableRecord` ผ่านหน้านี้ได้

`GET /__crimson/health` ในโหมดนี้แสดง `unknown` = method ที่ UI เรียกแต่ adapter ยังไม่มี handler (ตอบ `{}` หรือ `null`)

ตรวจรูปร่างที่ backend เดิมตอบ (GET อย่างเดียว): `node probe-legacy.cjs` — เทสต์ของ adapter: `node --test tests/adapter.test.cjs` จากโฟลเดอร์ `NEXT Overlay`

## ปรับคำตอบ (โหมด mock)

- `mocks\<Module>\<Method>.json` — คำตอบของ IPC method ตัวนั้นตามที่ adapter ต้องส่งกลับ (ข้อความดิบ)
- `mocks\_default.json` — คำตอบเมื่อไม่มี mock ของ method นั้น (ค่าตั้งต้น `{"status":200,"text":"{}"}`)
- `host-mock.js` — คำตอบแทน host ของคำสั่ง `QUERY_*` ที่ไม่ใช่ IPC คำสั่งที่ไม่มีในนี้ถูกบันทึกและตอบ `{}`

## ข้อควรรู้

- UI นี้ส่ง telemetry และอ่าน remote config จาก NVIDIA ทั้งสองสคริปต์เปิด Edge ด้วย
  `--host-resolver-rules` ที่บล็อกทุกชื่อโดเมนยกเว้น loopback และใช้ profile แยกใต้ `out\profile` — อย่าเอา URL ไปเปิดในเบราว์เซอร์ปกติ
- UI อ่าน config ของแอปจาก `..\www\assets\config\config.json` เทียบกับ `osc\` — harness ใช้ `NEXT Overlay\www` ถ้ามี
  ไม่งั้นอ่านจาก `NVIDIA App\www` ที่ติดตั้งไว้แบบอ่านอย่างเดียว (กำหนดเองด้วย `--www=<dir>`)
- ที่ route `#/` หน้าจะว่าง (สถานะ overlay ปิด) การเข้า `#/main-menu` ตรง ๆ จะถูกเด้งกลับ ต้องเปิดด้วย push `overlayToggle`
- shim จริงอยู่ที่ `NEXT Overlay\shims\crimson-shim.js` — harness serve ไฟล์เดียวกัน
