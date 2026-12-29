# P10 · WASAPI และ Audio Sync ใน Rust

[WASAPI](../../../Duluka%20Capture/crates/audio/src/wasapi.rs) · [Audio Manager](../../../Duluka%20Capture/crates/audio/src/manager.rs) · [Drift](../../../Duluka%20Capture/crates/audio/src/sync.rs) · [ชุดทดสอบ](../../../Duluka%20Capture/crates/audio/src/integration.rs)

## การรับเสียงและเวลา

Selection ปิดทั้งสองแหล่งโดยปริยาย รับเฉพาะ endpoint ID ที่ระบุ ตรวจทิศทางและสถานะก่อนเปิด WASAPI shared mode ขอ PCM16 48 kHz ผ่าน Windows audio conversion ระบบเป็น loopback stereo ไมค์ mono หากเปิดแหล่งที่สองล้มเหลว ให้ปิดแหล่งแรก หากอุปกรณ์หลุดระหว่างอัดให้หยุดเฉพาะแทร็กนั้นและคงเหตุผลไว้ ไม่มีการสลับอุปกรณ์

Audio Manager ผูกกับ jobId และ sessionId ของ P8 ใช้ QPC 100 ns ของ sample แรก จากนั้นคำนวณเวลาตามตำแหน่งเฟรมของแต่ละอุปกรณ์ ส่ง Block ที่มีเวลาเริ่มและสิ้นสุดแบบ exclusive กับ PCM แยกแทร็กให้ส่วนถัดไป บันทึก silent packet และ discontinuity แยกจากการเติมช่องว่าง เลือกเติมศูนย์เมื่อ device position ขาดไม่เกิน 100 ms ช่องว่างใหญ่หรือซ้อนทับให้หยุดแทร็ก รอทดสอบกรณี idle ยาวและ cursor ค้างกับอุปกรณ์จริง

## เกณฑ์จาก AudioDeviceDriftGate และ DesktopAvSessionClock เดิม

- ใช้มัธยฐานความต่างระหว่าง timestamp กับเวลาคาดจาก device position 9 ตัวอย่าง เกิน 20 ms เตือน เกิน 40 ms ติดต่อกัน 3 หน้าต่างปฏิเสธแทร็ก
- ไม่มีเวลาที่เชื่อถือได้ตั้งแต่ packet แรกหรือเสียติดกัน 5 ครั้งให้หยุดแทร็ก
- จบงานต้องมีอย่างน้อย 9 ตัวอย่างที่เชื่อถือได้ ไม่จบด้วย timestamp error และทั้งมัธยฐานกับเวลาจบเทียบวิดีโอต้องคลาดไม่เกิน 40 ms ตรวจทุกแทร็กที่เปิด ยังไม่ถือว่าไฟล์ผ่านการตรวจสื่อ

## ผลทดสอบ

ผ่าน Audio 11, Session 6, Video 4 และทดสอบ NVENC จริงด้วยภาพสังเคราะห์แยกอีก 1 รวม 22 รายการ ผ่าน fmt และ Release build พร้อม -Dwarnings

ทดสอบปิดเสียง เปิดเฉพาะระบบ เฉพาะไมค์ และเปิดคู่ ใช้ 1,000 packet ต่อแทร็กที่เปิด คิดเป็นเวลา 10 วินาทีจำลอง ค่ามัธยฐาน 0 ms สำหรับข้อมูลที่ตรงเวลา ตรวจพบเสียงขาดท้าย 50 ms และทดสอบค่าขอบ 40 ms ผ่าน รวมกรณีอุปกรณ์หายและ session เก่า

ยังไม่ได้เปิดไมค์หรือ loopback จริง ไม่ได้วัด drift ของฮาร์ดแวร์ การตรวจ endpoint จริงและการยืนยัน A/V sync ในไฟล์อยู่ P13 ส่วน P11 รับผิดชอบ AAC และ MP4
