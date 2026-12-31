# NEXT Dynamic Setup 4.10.1001.8 · Astra · HOLD

**ยังไม่ผ่าน Product บน MateBook** ตัวนี้เป็น candidate ภายในสำหรับตรวจโค้ดและการทำงานใน lab ไม่ได้ออก release หรืออัปเดต V2 ไม่มีการลงนามใหม่ ตัวตรวจ feed จะปฏิเสธการใช้ .8 กับ catalog ที่ผูก .7

## ต้นทางและไฟล์ส่งมอบ

- ต้นทางอยู่ที่ `V:\ShadowPlay-NEXT-Package-Validation\Dynamic-Setup-101\Ajaw-Automatic-Recovery\Rust Installer` และสำเนาก่อนแก้อยู่ที่ `..\baseline`
- ซอร์สสำหรับ build อยู่ที่ `..\candidate` ใช้ `tools\Build-Recovery-TestSetup.ps1` บน V: ใน PowerShell process แยก กำหนด Label ที่ยังไม่มี เช่น `-Label Verify8` ไม่มีขั้นตอนติดตั้ง
- `source.diff` เป็น patch เต็ม ใช้ `git -c core.autocrlf=false apply -p2 source.diff` จากสำเนาที่ยังไม่แก้ของต้นทาง .7 โดยระบุพาธไฟล์ diff ตามตำแหน่งจริง ตรวจ apply แล้วได้ไฟล์ตรงกับ candidate ทุกไฟล์ ส่วน `review.diff` สำหรับอ่านการเปลี่ยนแปลงโดยไม่นับความต่าง CRLF
- ตัวนอก `NEXT Setup.exe` ขนาด 3,099,648 ไบต์ SHA-256 `e4b48b7ad5a420d6dcb1cbc932147a538d4f4d1a97beab2017422a58300499ac`
- ตัวใน `stage\NEXT Setup Web.exe` SHA-256 `0e0238312bd5aa47dfbbe55be224b260b2fe530ea19676667fd415b0540552d0`
- ตรวจ catalog fixture .7 ด้วย public key จากซอร์ส ยืนยัน descriptor ของ Global และ CBTTEST และตรวจ hash ของ archive Launcher 4.10.1001.3 เดิม ไม่ได้แพ็ก Launcher ใหม่ ไม่มีการแก้ Ajaw Launcher UI, DEV, Production หรือ V2

## การทำงาน

1. Bootstrap รับที่มาและกันเปิดซ้ำ ใช้พื้นที่ชั่วคราวแยกและตรวจ inner image เหมือนเดิม จากนั้นแสดง Welcome ก่อนเริ่มตรวจ Product ใน worker thread ระหว่างตรวจ transaction ปิด Continue และป้องกันการออกกลางการกู้คืน เมื่อกู้สำเร็จจะตรวจ identity แล้วไปต่อในรอบเดียวกัน
2. ถ้าเปิดเอง เลือก Global หรือ Public Stable เมื่อ feed และ catalog ที่ตรวจลายเซ็นแล้วตรงกัน เมื่อมี Launcher เปิดหน้า Uninstaller ได้จาก Welcome ถ้ามี Build แล้วจะไม่เปิด Uninstaller อัตโนมัติ การเปลี่ยนไป Stable เป็นการเลือกของผู้ใช้และตรวจ downgrade ก่อน
3. Launcher เก่ายังใช้ handoff เดิมได้ ใน body ของ ticket ที่ redeem แล้ว รองรับฟิลด์เสริม `marker` เช่น `{"source":"Launcher","action":"Install","target":"Build","tag":"CBTTEST_4.10.1001.1_CBTTEST"}` ใช้ `channel` และ `version` ที่อยู่ใน body เดียวกัน Global ใช้ channel GLOBAL และไม่ส่ง tag ค่า action คือ Install, Update หรือ Uninstall ไม่เปิดช่อง CLI เพื่อส่งสิทธิ์เอง Install และ Update คำนวณจากของจริงและดาวน์โหลดเฉพาะ role ที่ต่าง ก่อนติดตั้งตรวจแผนซ้ำและตรวจอายุสิทธิ์
4. การอัปเดต Global จาก About คง Build เดิมเมื่อมี descriptor ที่เข้ากัน ถ้าไม่มีจะหยุด ผู้ใช้เลือกขอบเขตและการเก็บข้อมูลใน NEXT Uninstall ที่ตรวจ digest แล้ว Marker ไม่ยืนยันการลบแทนผู้ใช้
5. Advanced สำหรับ pending Global ตรวจหลักฐาน COMMITTED, owner, task, service และ process เดิม การซ่อมยอมรับ SCM Stopped ที่ PID 0 โดยไม่เรียก ping ตัวเก่า สถานะไม่แน่นอนถูกปฏิเสธ ตัวตรวจ Task รองรับ XML ที่ละ Enabled เมื่อเป็น true และรายงานบรรทัด policy ที่ไม่ผ่าน เวลารอ worker ตรวจซ้ำและส่งต่อข้อผิดพลาด การบังคับจบ worker เดิมที่มีอยู่ใน .7 ยังคงจำกัดเฉพาะ full-admin Global ที่ยืนยันว่าไม่มี Capture ตรงทั้ง PID, เวลาเริ่ม, path, token และ signed inventory ภายใต้ lock หลังปิด restart และรอออก ไม่มีการเรียกกับ process จริงในการทดสอบนี้
6. เมื่อไม่มีไฟล์ Product แต่พบ Service และ Task ค้าง จะเสนอ Advanced เฉพาะกรณี Service หยุดอยู่และหลักฐานเจ้าของตรงกัน เก็บข้อมูล Service, XML, SDDL และ digest ของ owner ใน journal แยกจาก fresh ปกติ ปิด Task ก่อนย้ายไฟล์ ลบ Task เก่าที่ตรวจซ้ำแล้วหลัง COMMITTED เท่านั้น เก็บข้อมูลเจ้าของเดิม กรณี rollback ที่ไม่มีไฟล์ปฏิบัติการเก่า Task ที่ปิดแล้วจะยังปิดไว้เพื่อไม่ให้เรียกไฟล์ที่หายไป
7. ก่อน COMMITTED เก็บภาพเดิมเพื่อ rollback หลัง COMMITTED กู้ต่อไปข้างหน้าและตรวจ readiness ก่อนรายงานสำเร็จ ถ้า pointer ไม่ถูกต้อง จะไม่สร้าง replacement gate เพื่อพยายามอ่าน transaction ที่ไม่ผ่านการตรวจ

8. ถ้าทุกแพ็กตรงกับ catalog และ SCM รายงาน Stopped จะเสนอ Repair เมื่อผู้ใช้ยืนยัน Setup จะตรวจ inventory และ owner ใหม่ ล็อก service image ตรวจ SID และยืนยันว่ามี Task ถูกโหมดและไม่มี worker หรือ Capture ทำงานก่อนเริ่ม Service และ worker ตรวจ readiness อีกครั้ง ทางนี้ไม่เปลี่ยนแพ็กหรือปรับ SCM config ถ้า Service เริ่มได้แต่ worker ไม่พร้อมจะรายงานไม่สำเร็จและไม่หยุด Service ซ้ำ

## ผลตรวจใน lab

ดู log ในโฟลเดอร์ `evidence` และรายการเคสใน `recovery.tsv` สคริปต์ QA ต้นฉบับอยู่ที่โฟลเดอร์แม่ ใช้จาก working directory `candidate` ภายใต้ `..\env.ps1`

| ชุด | ผลและขอบเขต |
|---|---|
| Rust .8 | ผ่าน 197 ไม่ผ่าน 0 ข้าม 22 ในคำสั่งหลัก แบ่งเป็น lib 74, UI host 68, bootstrap 28, image 3, permission 12, supersession 12 ดู validation-final.log |
| Setup UI | ผ่าน 7 สถานการณ์ด้วย Node DOM จำลอง ตรวจ Welcome, Continue, Stable, Uninstaller, Advanced, Cancel ก่อนและหลัง seal ไม่ใช่การเปิด WebView2 จริง |
| Task | Windows PowerShell mock ผ่าน 2 รูปแบบ direct และ bootstrap รวม owner/action ผิด, ACL ต่าง, activity, การปิดและการลบซ้ำ ข้อความ task-check ใน log มาจากเคสปฏิเสธที่ตั้งใจ |
| Uninstaller | ผ่าน 44 จาก 44 ด้วย Tests.exe ของ Maintenance บน NTFS แยกและ lifecycle จำลอง รอบแรก ACL โฟลเดอร์จำลองกว้างไปจึงถูกปฏิเสธ รันซ้ำในโฟลเดอร์ใหม่ที่ใช้ ACL ต้นแบบ โดยไม่แก้สิทธิ์ระบบจริง |
| Evidence | ผ่าน 2 เคสตรวจหลักฐานปลอมและ NTFS alternate streams โดย redirect พาธทดสอบไปยังสำเนา evidence-qa และใช้เวอร์ชัน fixture .2 |
| EXE | ตรวจ PE ทั้งคู่, 7z, digest ที่ฝัง, uninstaller ที่ฝัง และ SHA-256 ของ bootstrap ของ worker ดู build-final.log และ verify-final.log |

ตรวจ archive เดิมกับ .8 ครั้งสุดท้ายผ่านใน roles-final.log รวม 1,164 ไฟล์ แบ่งเป็น Launcher 306, Runtime 139 และ CBTTEST 719 ตรวจ hash และขนาดตรงกับ pin ของ .7 ดู archive-hashes.log การจำลอง catalog สำหรับ .8 ใช้ ephemeral test signer และตรวจว่าระบบ production ปฏิเสธลายเซ็นทดสอบ ไม่มีการลงนามจริง
     
## ขอบเขตของ crash matrix

ผ่าน 498 กรณีที่นับไม่ซ้ำหลังทดสอบซ้ำ แบ่งเป็น Fresh 46, Full 50, Replace 130, Runtime 82, Selective 94, Retry 30 และ Damage 66 ไม่ใช่การติดตั้ง Product 498 ครั้ง

ใช้ subprocess ใน V: กับ signed synthetic fixture ของ RC107 ซึ่ง pin Setup .2 มีการหยุดเฉพาะ subprocess ทดสอบที่จุดก่อนและหลังเขียน journal, pending pointer, ย้ายไฟล์, COMMITTED, rollback และ activation ตรวจสภาพไฟล์หลังเปิดตัวกู้คืนซ้ำ ชุดทดสอบนี้ใช้ registration จำลอง ไม่ได้เรียก Service/Task ของเครื่องจริง

รอบแรกใน crash.log พบ pointer-tamper 4 ตำแหน่งที่สร้าง .next-replacement-gate ระหว่างปฏิเสธ pointer จึงแก้ให้ตัวอ่านเปิดได้เฉพาะ gate เดิมและรัน damage ใหม่ทั้ง 66 เคส ผลของ damage.log แทนชุด damage ใน crash.log โดยใช้ชื่อเคสตรงกัน ชุดอื่นเป็นผลจากซอร์สระหว่างพัฒนา ก่อนเพิ่มการยอมรับ Fresh Stable และการซ่อม Service ที่แพ็กเป็นรุ่นปัจจุบัน จึงใช้ผลเหล่านี้เป็นหลักฐานเฉพาะการกู้คืน ไม่ถือว่าติดตั้ง .8 บน Windows จริงผ่านแล้ว

## ยังไม่ยืนยัน

- ต้องใช้ feed ทดสอบที่ลงนามและผูก SHA-256/ขนาด/เวอร์ชัน .8 โดยผู้ดูแล release จึงจะทดสอบออนไลน์ครบได้ ไม่มีการปรับ pin หรือลดการตรวจลายเซ็น
- ยังไม่ได้ทดสอบบน MateBook, SCM/Task Scheduler จริง, UAC หลายบัญชี, worker และ Capture ขณะบันทึกจริง, Launcher .3 ส่ง marker ใหม่, About end-to-end หรือการตัดไฟเครื่องจริง
- ไม่ทราบ policy ข้อที่ทำให้ Task จริงบน MateBook ล้มเหลวใน .7 การรองรับ XML และการทดสอบ mock ยังยืนยันการซ่อมเครื่องนั้นไม่ได้
- ถ้าไม่มีหลักฐาน owner, มีไฟล์เสียบางส่วนจนยืนยัน inventory ไม่ได้, ค้างเฉพาะ Task หรือเฉพาะ Service, มี Service ที่วิ่งอยู่แต่ไฟล์หาย หรือมี journal ที่พิสูจน์ไม่ได้ ระบบจะหยุดและรักษาหลักฐาน ไม่รองรับการล้างทิ้งทั่วไป Advanced สำหรับ pending Global ต้องมี Launcher ทดแทนที่ผ่านข้อกำหนด ไม่ครอบคลุมการสร้าง Build ที่สูญหายจากไฟล์เสีย
- กรณี Service หยุดแต่ worker ยังทำงานอยู่ หรือ Service กำลังทำงานแต่ไม่ตอบสนอง ยังไม่รองรับการซ่อมแบบไม่มีแพ็กใหม่ จะไม่รายงาน Up to date หากตรวจ readiness ไม่ผ่าน



