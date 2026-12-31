[หน้าหลัก](README.md) · [ก่อนหน้า — Engines](03-Engines-and-Media.md) · [ถัดไป — แผนงาน](05-Roadmap.md)

# 04 · CLI, NEXT Container และ NEXT Overlay

**P14** เชื่อม NEXT Container เป็นศูนย์กลางข้อมูลและการสื่อสาร **P15** เชื่อม NEXT Overlay ซึ่งเป็นหน้า UI และ NEXT Helper / NEXT Backend

## สองเส้นทางสำหรับคำสั่งเดียวกัน

- หลัก · NEXT Overlay / NEXT Helper / NEXT Backend ↔ NEXT Container ↔ NEXT Capture
- ทางเลือก · ไคลเอนต์ที่ได้รับอนุญาต ↔ NEXT Capture โดยตรง พร้อม NEXT Capture ↔ NEXT Container เพื่อให้สถานะตรงกัน

NEXT Overlay แสดงตัวเลือกและผล ส่งค่าผู้ใช้และคำสั่งผ่าน API เท่านั้น NEXT Capture เป็นผู้ตรวจสิทธิ์และ revision ตัดสินงานและสั่ง Duluka ทั้งสองทางใช้ requestId และ jobId ชุดเดียวกัน ห้ามส่ง Start สองทางพร้อมกัน เมื่อขาดการตอบรับให้อ่าน Snapshot และตรวจงานเดิมก่อน ห้ามสลับเส้นทางแล้วเริ่มซ้ำ

[ดูภาพรวมและลำดับคำสั่ง](06-Diagrams.md)

## จุดเชื่อมตามซอร์สที่มีอยู่

อ้างอิง working tree วันที่ 27 ธันวาคม 2026 รายการนี้เป็นผลจากการอ่านซอร์ส ยังไม่มีการทดสอบกับโปรแกรมที่เปิดใช้งานจริง

| สิ่งที่มีอยู่ | ผลต่อการออกแบบ |
|---|---|
| [NEXT Helper](../../Overlay%20On-Screen%20Control/OSC/NEXT%20Overlay/NEXT%20Helper/README.md) รับคำขอในเครื่องที่ 59014 ส่งรายการที่รองรับไปยัง [NEXT Backend](../../Overlay%20On-Screen%20Control/OSC/NEXT%20Overlay/Backend/NEXT%20Backend/README.md) ที่ 59015 | ให้ Helper รับ Crimson IPC และ Backend ดูแลการเชื่อมต่อกับ Gateway ในอนาคต ไม่เพิ่มช่องสั่ง Engine โดยตรงจากหน้าเว็บ |
| [Container User Chain](../../NEXT%20Container/src/NEXT%20Container/core/user_chain.rs) ดูแล Backend, Helper, OSC128 และ SPHelper | แยกอายุ NEXT Capture จากกลุ่มหน้าต่าง Overlay ให้เปิด Overlay ใหม่ได้ระหว่างบันทึก |
| [Container API และการทดสอบ dispatch](../../NEXT%20Container/src/NEXT%20Container/core/api.rs) ปล่อยคำสั่ง Record เดิมบางรายการเป็น `handled: false` | ต้องมีสัญญา Gateway และทดสอบเส้นทางใหม่ก่อนเปิดใช้จริง ห้ามให้ handler เก่าและใหม่ตอบ Start เดียวกัน |
| [Native UI Manifest](../../Overlay%20On-Screen%20Control/OSC/NEXT%20Overlay/Backend/src/Module/NativeUI/build-manifest.cjs) มีทางเข้าการตั้งค่าบันทึกในโหมด Preview และปิดการสลับ Replay ที่ยังไม่รองรับ | คงพฤติกรรมเดิมไว้จนถึง P15 เปิดปุ่มตามความสามารถที่ Backend ยืนยัน รักษา Native Angular และไฟล์ vendor เดิม |
| [OBS ฝั่ง Container](../../NEXT%20Container/src/NEXT%20Container/core/obs.rs) มีการรับสถานะ OBS และ [Gallery Storage](../../Overlay%20On-Screen%20Control/OSC/NEXT%20Overlay/Backend/NEXT%20Backend/src/gallery_storage.rs) มีการจัดการปลายทาง | สถานะ OBS ภายนอกแยกจากงานของ NEXT Capture หลังเลือกโฟลเดอร์แล้วต้องตรวจความพร้อมของ Engine แยกอีกครั้ง |

[ข้อแก้ไขเดิม](../../../docs/architecture/AMENDMENT-20261029-NATIVE-AND-CONTROL-OWNERSHIP.md) เรียกตัวกลางฝั่ง UI ว่า NodeAPI ในแบบใหม่นี้เสนอให้ Helper และ Backend ปัจจุบันรับหน้าที่เดียวกัน รักษาลำดับ UI → ตัวกลาง → Container → Capture ต้องทบทวนการย้ายเส้นทางก่อนเปิดจริง

## สัญญาคำสั่งที่เสนอ

| คำสั่ง | บทบาทและผลตอบกลับ |
|---|---|
| Health | ระบุเวอร์ชันที่รองรับ `runtimeId` และความพร้อมของบริการ แยกจากความพร้อมอัด |
| GetCapabilities | แสดง Engine และข้อจำกัดพร้อมเหตุผล รวมถึงระดับหลักฐานของแต่ละตัวเลือก |
| GetConfig / UpdateConfig | อ่านค่าพร้อม revision การเขียนต้องส่ง revision ที่อ่านมา หากล้าสมัยให้โหลดใหม่ |
| Start | ส่ง `requestId` ประเภทงานและ revision ของค่าที่เลือก คืน Accepted พร้อม `jobId` หรือ Rejected พร้อมเหตุผล |
| Stop | ส่ง `requestId` และ `jobId` ที่ต้องการหยุด ตอบรับแยกจากผลการตรวจไฟล์ |
| Status / GetResult | คืน Snapshot ปัจจุบันหรือผลของงานตามรหัส พร้อมเวลาที่ตรวจสถานะได้ล่าสุด |
| Subscribe | ส่งเหตุการณ์เปลี่ยนสถานะ ความคืบหน้า คำเตือน และผลล่าสุด โดยมีลำดับกำกับ |

รายละเอียดของ V1 อยู่ใน [สัญญาข้อมูล P0](P0/Contracts.md) P3 มี Named Pipe สำหรับ CLI แล้ว ส่วนการเชื่อมระบบใหม่ยังอยู่ในแผน ความสามารถ Pause, Replay และ Screenshot อยู่นอก V1

### กฎสำหรับ Named Pipe และการส่งเหตุการณ์

- ใช้ช่องทางภายในเครื่อง กำหนดสิทธิ์ตามผู้ใช้และ Windows session ตรวจตัวตนทั้งปลายรับและผู้เรียกก่อนอนุญาตให้เปลี่ยนสถานะ จำกัดขอบเขตแยกจากงานบริการส่วนกลาง
- กำหนดเวอร์ชันการสื่อสาร ขนาดสูงสุดต่อข้อความ จำนวนคำขอค้าง และเวลารอ ปฏิเสธเวอร์ชันที่เข้ากันไม่ได้ก่อนดำเนินการ
- คำสั่งที่เปลี่ยนสถานะต้องมี `requestId` เก็บประวัติคำตอบในขอบเขตที่กำหนด เมื่อหมดอายุหรือไม่ทราบผล ให้ตรวจ Status ก่อนตัดสินใจ ห้ามส่ง Start ใหม่เอง
- Client เก็บ `runtimeId` และ `revision` ล่าสุด เมื่อมีช่องว่างในลำดับ คิวเต็ม หรือ Runtime เปลี่ยน ให้โหลด Snapshot ใหม่ก่อนแสดงผล คิว Event มีขนาดจำกัดและห้ามทำให้ Engine รอ UI
- ไม่ส่งข้อมูลภาพ เสียง token หรือพารามิเตอร์เปิดโปรเซสอิสระผ่านช่องควบคุม เปิดเฉพาะรายการคำสั่งที่อนุญาต
- ใช้ Start และ Stop ที่ระบุเจตนาชัดเจน เมื่อผู้ใช้กด Hotkey แบบสลับ ให้ Gateway ตรวจ Snapshot และสถานะคำสั่งค้างก่อนแปลงเป็นคำสั่งเดียว หากยังไม่รู้สถานะให้สอบถามใหม่

## เมื่อเชื่อมครบแล้ว

| สิ่งที่เกิดขึ้น | พฤติกรรมที่ต้องพิสูจน์ |
|---|---|
| ผู้ใช้กด Record ใน UI | Helper และ Backend ส่งผ่าน Gateway หนึ่งครั้ง แสดงกำลังเริ่มจน Engine ยืนยัน |
| ผู้ใช้กดคีย์ลัด | SPHelper ส่งเข้าเส้นทางที่มีเจ้าของคำสั่งเดียว ตรวจคีย์ซ้ำและไม่ส่งซ้ำผ่าน UI |
| เกมเปลี่ยนหรือ GPU Manager ส่งข้อมูลใหม่ | ใช้เป็นบริบทประกอบการตรวจแผน ห้ามเปลี่ยนจอหรือเริ่มอัดเอง |
| ปิด Overlay หรือเปิดใหม่ | งานคงเดิม เมื่อเปิดใหม่ให้โหลด Snapshot และแสดงเวลาจากงานเดิม |
| NEXT Container User ล้มแล้วเริ่มใหม่ | NEXT Capture ต้องยังอยู่ ตรวจตัวตนก่อนเชื่อมกลับ ห้าม Supervisor เปิดตัวซ้อนหรือเล่นคำสั่งเดิมซ้ำ |
| NEXT Capture หรือ Engine หายไป | UI แสดง Unknown สำหรับงานที่ยังไม่ทราบผล รอการตรวจจาก Journal ตาม [บท 02](02-Session-Lifecycle.md) |
| มีผลสุดท้าย | ส่งผลพร้อมรหัสงานและหลักฐานที่แสดงได้ แจ้งครั้งเดียว บอกกรณี Partial และ Unverified แยกจาก Saved |

**เงื่อนไขผ่านการเชื่อมระบบ** ต้องได้ `jobId` เดียวตลอดเส้นทางจากปุ่ม Record ถึงผลหลัง Stop แม้ระหว่างทางปิด Overlay หรือเริ่ม Container User ใหม่ การทดสอบใช้แหล่ง Synthetic ที่ระบุชัด เพื่อไม่ให้ผู้ใช้เข้าใจว่าบันทึกหน้าจอจริงแล้ว
