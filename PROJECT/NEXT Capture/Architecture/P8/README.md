# P8 · Duluka RecordingSession และ Clock

[ซอร์ส](../../../Duluka%20Capture/crates/session/src/lib.rs) · [ชุดทดสอบ](../../../Duluka%20Capture/crates/session/src/tests.rs) · [วิธี build](../../../Duluka%20Capture/README.md)

หนึ่ง Engine รับงานได้ทีละหนึ่ง session ใช้ jobId จาก Controller และ sessionId จาก CoCreateGuid ตรวจทั้งสองค่าก่อนรับ callback ทุกครั้ง เมื่อเชื่อม IPC ใน P12 ต้องให้ runtime ใช้ Engine กลางตัวเดียว

- เริ่มที่ Starting จนได้รับเฟรมจริงแรก เสียงอย่างเดียวไม่ทำให้เป็น Recording
- Stop ระหว่างเริ่มเข้าสู่ Cancelling หากเริ่มอัดแล้วให้ Draining → Finalizing เมื่อผิดพลาดให้ Failing รอผู้ควบคุม worker ยืนยัน quiesced ก่อนปล่อยทรัพยากรและเปิดรอบใหม่ ผลปกติเป็น Unverified จนมีการตรวจสื่อ
- เวลาอ้างอิง QPC ร่วม แปลงเป็นหน่วย 100 ns ด้วยจำนวนเต็มและปัดครึ่งขึ้นตาม DesktopAvSessionClock.cs ตรวจลำดับ PTS และ generation โดยไม่เริ่มนาฬิกาใหม่เมื่อสลับแหล่งภาพ
- System และ Mic ใช้ตำแหน่งตัวอย่างแยกกัน ยึด timestamp แรกของ WASAPI ที่อยู่ในหน่วย 100 ns อยู่แล้ว ปฏิเสธช่องว่างโดยไม่แก้เวลาเอง รอการจัดการ gap และ drift ใน P10

ผล Release ใน workspace Duluka ผ่าน 12/12 รวม 6 การทดสอบ P8, 3 Audio และ 3 Video เปิด mock-nvenc เฉพาะตอนทดสอบ ตรวจ fmt และ build ปกติผ่าน ใช้ QPC และ GUID จริง ส่วนเฟรม packet และการคืนทรัพยากรเป็นข้อมูลทดสอบ ผ่านการเปิดปิด 100 รอบ ไม่มีการอัดหน้าจอหรือเสียงจริง
