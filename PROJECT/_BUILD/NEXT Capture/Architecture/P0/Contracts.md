> บันทึก P0–P5 ก่อนปรับแผน ใช้อ้างอิงผลเดิมเท่านั้น ดู [Roadmap ปัจจุบัน](../05-Roadmap.md) สำหรับ P6 เป็นต้นไป

[P0](README.md) · [เวลาและเกณฑ์ตรวจรับ](Acceptance.md) · [วงจรงาน](../02-Session-Lifecycle.md)

# P0.2 · สัญญาข้อมูล NEXT Capture V1

เอกสารนี้กำหนดรูปข้อมูลสำหรับการพัฒนา ตั้งแต่ P1 ใช้เฉพาะ Config ส่วนคำสั่งผ่าน Named Pipe เริ่มใน P3 ตัวอย่างทั้งหมดเป็นข้อมูลสมมติ ใช้รหัสสั้นเพื่อให้อ่านลำดับเหตุการณ์ได้

## 1. รูปแบบและเวอร์ชัน

- Named Pipe ใช้ JSON แบบ UTF-8 หนึ่ง object ต่อข้อความ นำหน้าด้วยความยาวข้อมูล 4 ไบต์แบบ unsigned little-endian ไม่นับตัวบอกความยาวในขนาดข้อมูล ตรวจขนาดก่อนจองหน่วยความจำ ปิดการเชื่อมต่อเมื่ออ่านขอบเขตข้อความต่อไปไม่ได้
- `version` เป็นเลขจำนวนเต็มของสัญญา IPC เริ่มที่ 1 ส่วน `schemaVersion` ของ Config และ Journal แยกกัน เริ่มที่ 1 เช่นกัน ปฏิเสธรุ่นที่ไม่รองรับก่อนเปลี่ยนข้อมูล เก็บไฟล์เดิมไว้หากย้ายรุ่นไม่ได้
- ชื่อฟิลด์ใช้ camelCase และแยกตัวพิมพ์ ข้อความสั่งงานต้องมีเฉพาะฟิลด์ที่กำหนด ห้ามคีย์ซ้ำหรือแปลง string เป็น boolean อัตโนมัติ ฝั่งอ่านข้ามฟิลด์เพิ่มเติมในคำตอบได้ถ้าความหมายเดิมไม่เปลี่ยน การเปลี่ยนความหมายหรือเพิ่มฟิลด์บังคับต้องเปลี่ยนรุ่น
- `id` คือ string ASCII ไม่ว่าง ยาวไม่เกิน 64 ตัว ใช้อักษร ตัวเลข ขีดกลาง หรือขีดล่าง การใช้งานจริงต้องสร้างรหัสไม่ซ้ำข้ามการเปิดโปรแกรม ห้ามใช้ PID เดี่ยวเป็น id
- `uint` คือจำนวนเต็มไม่ติดลบที่ JSON client อ่านได้ตรงกัน สูงสุด 9,007,199,254,740,991 เวลาปฏิทินใช้ string UTC แบบ RFC 3339 ลงท้าย Z ระยะเวลาใช้จำนวนเต็มมิลลิวินาทีและนาฬิกา monotonic เครื่องหมาย `?` ในตารางหมายถึงยอมรับ null อย่างชัดเจน
- `runtimeId` เปลี่ยนเมื่อ Runtime เริ่มใหม่ `revision` เพิ่มเมื่อ Snapshot ที่เผยแพร่เปลี่ยน `configRevision` เพิ่มเมื่อบันทึกการตั้งค่าสำเร็จ `sequence` เป็นลำดับการเขียนของ Journal หนึ่งงาน ตัวเลขสามชุดนี้แทนกันไม่ได้

## 2. Config สำหรับ P1

ค่าเริ่มต้นของเอกสารตั้งค่าในสภาพแวดล้อมทดสอบ

```json
{
  "schemaVersion": 1,
  "configRevision": 1,
  "engineId": "ffmpeg",
  "source": "Synthetic",
  "profile": "marker-30",
  "systemAudio": false,
  "microphone": false,
  "outputFolder": "Synthetic"
}
```

| ฟิลด์ | ชนิดและข้อจำกัด |
|---|---|
| schemaVersion, configRevision | uint บวก เริ่ม 1 เก็บทั้งคู่เมื่อเขียนไฟล์ |
| engineId | id ค่า ffmpeg เป็นตัวเลือก ยังต้องตรวจว่ามี Engine จริง ค่า test ใช้เฉพาะ test harness ที่แยกจากโปรแกรมปกติ |
| source, profile | string ระบุ Synthetic และโปรไฟล์ที่รู้จักตาม [ชุดทดสอบ](Acceptance.md) |
| systemAudio, microphone | boolean บังคับ false ทั้งคู่ใน V1 ปฏิเสธ true โดยไม่เปิดอุปกรณ์ |
| outputFolder | string ชื่อโฟลเดอร์ย่อยหนึ่งชั้นภายใต้พื้นที่ผลทดสอบ ห้าม absolute path, อักขระคั่นทางเดิน, จุดย้อนกลับ และปลายทางที่ resolve หลุดจากพื้นที่ที่อนุญาต |

โหลดครั้งแรกเมื่อไม่พบไฟล์ให้สร้างค่าเริ่มต้นหนึ่งครั้ง หากอ่านไฟล์ที่มีอยู่ไม่ได้ ห้ามเขียนทับด้วยค่าเริ่มต้น ใช้ไฟล์ชั่วคราวในโฟลเดอร์เดียวกันและแทนที่หลังตรวจข้อมูลและเขียนสำเร็จแล้ว การแก้ค่าใช้กับงานถัดไป งานเก่าถือสำเนาของตน

## 3. คำสั่งและคำตอบ

ทุกคำขอใช้ `version:uint`, `requestId:id`, `command:string` และ `body:object` ฟิลด์ที่แสดงในตารางเป็นฟิลด์บังคับใน body เว้นแต่ระบุว่าเลือกได้

| command | body | ข้อมูลที่คืน |
|---|---|---|
| Health | ว่าง | runtimeId, runtimeState, canStart, reason |
| PreviewPlan | mode เป็น Manual หรือ Auto และ encoders เป็นรายการเรียงลำดับ | Ok พร้อม requested, resolved, actual, storage และ reason เมื่อแผนไม่พร้อม ดู [P5](../P5/README.md) |
| GetCapabilities | ว่าง | engines เป็นรายการ engineId, engineState, features ที่รับได้, source และ reason |
| GetConfig | ว่าง | Config ฉบับปัจจุบัน |
| UpdateConfig | runtimeId, expectedConfigRevision:uint, settings:object ครบชุดยกเว้นสองฟิลด์เวอร์ชัน | คืน Config ใหม่เมื่อบันทึกสำเร็จ หาก revision ไม่ตรงให้ client อ่านใหม่ |
| Start | runtimeId, expectedRevision:uint, expectedConfigRevision:uint, kind เท่ากับ ManualRecording | Accepted พร้อม jobId เมื่อเก็บเจตนาถาวรแล้ว ไม่ต้องรอเฟรมแรก |
| Stop | jobId | Accepted พร้อม jobId เมื่อรับเจตนาหยุด หากงานจบแล้วคืน Result เดิม |
| Status | ว่าง | Snapshot พร้อมสถานะล่าสุดของงานที่ยังไม่จบและรหัสผลล่าสุด |
| GetResult | jobId | Result ที่บันทึกแล้ว หรือ Pending พร้อมสถานะงานที่ยังไม่จบ |
| Subscribe | ว่าง | คืน Snapshot และจองลำดับ Event ถัดไปในขั้นเดียว ใช้การเชื่อมต่อนี้เพื่อรับเหตุการณ์จนปิด |

คำตอบทุกชุดมี `version`, `requestId`, `runtimeId`, `revision`, `status`, `data:object?` และ `error:object?` สถานะมี Ok, Accepted, Pending หรือ Rejected ถ้าปฏิเสธให้ใช้ data เป็น null และคืน error ที่มี `code:string`, `retryable:boolean` และ `jobId:id?` สำหรับงานที่ client มีสิทธิ์เห็น เมื่อสำเร็จให้ error เป็น null

**ลำดับตรวจ** ตรวจผู้ส่งและรูปแบบก่อนค้นคำขอเดิมจากเจ้าของเดียวกัน เปรียบเทียบ command และค่าทุกฟิลด์หลังตรวจชนิดโดยไม่อิงลำดับคีย์ จากนั้นจึงตรวจว่างานเดิมยังค้างหรือไม่ ตรวจ runtimeId กับ revision และตัดสินคำสั่งใหม่ภายใต้ผู้เขียนรายเดียว

- ถ้าตรงกับคำสั่งที่รับแล้ว ให้คืนการตอบรับเดิมพร้อมรหัสงานเดิม ใช้ runtimeId และ revision ของผู้ตอบปัจจุบัน Client อ่าน Status หรือ GetResult เพื่อตรวจความคืบหน้าอีกครั้ง
- ถ้า id เดิมแต่เนื้อหาเปลี่ยน ให้ปฏิเสธ หาก Start ใหม่อ้าง Snapshot เก่าแม้กลับมา Idle แล้ว ให้ปฏิเสธเพื่อกันการเริ่มงานล่าช้า ห้ามเปลี่ยน revision และส่ง Start ใหม่โดยไม่มีเจตนาจากผู้ใช้
- Stop ผูกกับ jobId โดยตรง จึงไม่ถูกขัดขวางจากการเปลี่ยน revision ระหว่างอัด หากงานเป็น Unknown ให้บันทึกเจตนาหยุดได้ แต่สั่ง Engine เมื่อยืนยันว่าเป็นงานนั้นเท่านั้น
- การเขียน Config ใช้ expectedConfigRevision เป็นเงื่อนไขกันการเขียนซ้ำ หากคำตอบสูญหายข้ามการเปิด Runtime ให้อ่านค่าปัจจุบันก่อน ห้ามเขียนค่าจาก cache กลับเอง

ตัวอย่างคำขอ A หลังอ่าน Snapshot ที่ revision 10 และการตอบรับที่ revision 11

```json
{"version":1,"requestId":"A","command":"Start","body":{"runtimeId":"R1","expectedRevision":10,"expectedConfigRevision":3,"kind":"ManualRecording"}}
```

```json
{"version":1,"requestId":"A","runtimeId":"R1","revision":11,"status":"Accepted","data":{"jobId":"J1"},"error":null}
```

## 4. Snapshot และ Event

Snapshot ใช้ `runtimeId:id`, `revision:uint`, `runtimeState:string`, `engineId:id`, `engineState:string`, `configRevision:uint`, `canStart:boolean`, `reason:string?`, `recordingState:string`, `activeJob:object?`, `lastResultJobId:id?` และ `observedAt:UTC` ค่าสถานะใช้ตาม [ตารางสามชุด](../02-Session-Lifecycle.md) ค่า Offline เป็นการตีความฝั่ง client เมื่ออ่านไม่ได้

activeJob มี `jobId:id`, `sessionId:id?`, `engineId:id`, `source:string`, `configRevision:uint` ของงาน, `startedAt:UTC?`, `elapsedMs:uint?`, `stopRequested:boolean` และ `plan:object` ที่แยก requested, resolved, actual ตาม [บท 01](../01-NEXT-Capture.md) ส่วนที่ยังไม่มีข้อมูลให้เป็น null ค่า config รากอาจใหม่กว่าที่ตรึงไว้กับงาน เมื่อ Idle ให้ activeJob เป็น null และห้ามเป็น canStart หากยังมีงานหรือยังไม่พร้อม

ตัวอย่าง Snapshot ระหว่างอัดหลังยืนยันความคืบหน้า แสดงเฉพาะข้อมูลแผนที่เปิดเผยต่อ client

```json
{
  "runtimeId":"R1","revision":13,"runtimeState":"Ready",
  "engineId":"ffmpeg","engineState":"Busy","configRevision":3,
  "canStart":false,"reason":"busy","recordingState":"Recording",
  "activeJob":{
    "jobId":"J1","sessionId":"F1","engineId":"ffmpeg","source":"Synthetic",
    "configRevision":3,"startedAt":"2026-12-27T13:00:00Z","elapsedMs":500,
    "stopRequested":false,
    "plan":{"requested":{"profile":"marker-30"},"resolved":{"profile":"marker-30"},"actual":{"profile":"marker-30"}}
  },
  "lastResultJobId":null,"observedAt":"2026-12-27T13:00:00.500Z"
}
```

Event มี `version:uint`, `runtimeId:id`, `revision:uint`, `type:string`, `jobId:id?` และ `snapshot:object` ชนิด SnapshotChanged, Warning หรือ ResultReady เผยแพร่ Snapshot หนึ่งชุดต่อ revision เมื่อมีหลายเหตุพร้อมกันให้ใช้ ResultReady ก่อน Warning ก่อน SnapshotChanged เลิกใช้ข้อมูลเก่าหาก runtimeId เปลี่ยน หากลำดับขาดให้ Subscribe ใหม่ หากได้รับ revision เดิมซ้ำให้ทิ้ง เมื่อมีผลให้เรียก GetResult ตาม jobId และป้องกันแจ้งผลซ้ำด้วย jobId

ตัวอย่าง Stop และ Event หลังเก็บผล J1 สำเร็จ โดยข้ามเหตุการณ์ระหว่างปิดไฟล์ในตัวอย่างนี้

```json
{"version":1,"requestId":"B","command":"Stop","body":{"jobId":"J1"}}
```

```json
{
  "version":1,"runtimeId":"R1","revision":18,"type":"ResultReady","jobId":"J1",
  "snapshot":{
    "runtimeId":"R1","revision":18,"runtimeState":"Ready","engineId":"ffmpeg",
    "engineState":"Ready","configRevision":3,"canStart":true,"reason":null,
    "recordingState":"Idle","activeJob":null,"lastResultJobId":"J1",
    "observedAt":"2026-12-27T13:00:03Z"
  }
}
```

## 5. Result และ Journal

Result บังคับมี `jobId:id`, `sessionId:id?`, `engineId:id`, `source:string`, `outcome:string`, `reason:string?`, `endedAt:UTC`, `outputs:array` และ `verification:object` ใช้ผลห้าประเภทตาม [เกณฑ์สื่อ](../03-Engines-and-Media.md) กรณีไม่มีไฟล์ outputs เป็นรายการว่าง ถ้าไม่ใช่ Saved ต้องระบุเหตุผล

แต่ละไฟล์ใช้ `fileId:id`, `relativePath:string` ภายในพื้นที่งาน และ `durationMs:uint?` การตรวจมี `level` เป็น None, Structural หรือ FullDecode, `passed:boolean?` และจำนวน `expectedFrames`, `decodedFrames`, `audioTracks` เป็น uint หรือ null กรณียังวัดไม่ได้ V1 ให้ Saved เฉพาะ FFmpeg Synthetic ที่ผ่านเกณฑ์ครบและยืนยันไฟล์ปลายทางแล้ว

ตัวอย่างข้อมูลใน data ของ GetResult สำหรับงานที่หยุดเมื่อครบ 60 เฟรม

```json
{
  "jobId":"J1","sessionId":"F1","engineId":"ffmpeg","source":"Synthetic",
  "outcome":"Saved","reason":null,"endedAt":"2026-12-27T13:00:02Z",
  "outputs":[{"fileId":"O1","relativePath":"J1/marker.mp4","durationMs":2000}],
  "verification":{"level":"FullDecode","passed":true,"expectedFrames":60,"decodedFrames":60,"audioTracks":0}
}
```

Journal เป็นข้อมูลภายในเครื่อง เก็บสถานะสะสมแบบหนึ่งไฟล์ต่องาน เขียนไฟล์ถัดไปให้สมบูรณ์ก่อนแทนที่ เก็บฉบับก่อนหน้าที่อ่านได้ เมื่อพบความเสียหายให้ตรวจสอบก่อนนำข้อมูลเก่ามาใช้ ห้ามอนุมานว่า Engine ไม่เคยเริ่มจากไฟล์สำรองเพียงอย่างเดียว

| ฟิลด์ | ข้อกำหนด |
|---|---|
| schemaVersion, sequence, updatedAt | uint รุ่น 1, uint เพิ่มขึ้นทุกครั้งที่เขียนสำเร็จใน job เดียวกัน, เวลา UTC |
| jobId, owner, acceptedCommands | id, ข้อมูล channel และ Windows session, รายการ requestId กับ command และ body ที่ผ่านการตรวจแล้วสำหรับ Start กับ Stop ที่รับ |
| config, plan | สำเนาค่าทั้งชุดที่เริ่มงาน และ requested, resolved, actual พร้อมหลักฐานที่ได้รับ |
| stage, stopRequested | ลำดับงาน Accepted → LaunchIntent → Running → Finalizing → Verifying → Completed และ boolean เจตนาหยุดที่ต้องรักษาข้ามทุกช่วง อาจข้ามช่วงเมื่อยกเลิกหรือล้มเหลว |
| engineIdentity | object หรือ null ระบุ engineId, sessionId, ตำแหน่งโปรแกรม, PID, เวลาเริ่มโปรเซส, Windows session และหลักฐานอ้างงานที่ตรวจได้ ห้ามเก็บ token |
| artifacts, result | รายการตำแหน่งไฟล์ชั่วคราวและปลายทางภายใต้พื้นที่งาน พร้อม Result หรือ null จนกว่าจะสรุปได้ |

บันทึก LaunchIntent ก่อนเรียก Engine และบันทึก Completed พร้อม Result ก่อนปล่อยสิทธิ์งานและส่ง Event หากผลยังไม่แน่ชัดให้คง stage ล่าสุดพร้อมข้อมูลข้อผิดพลาด การตรวจสถานะหลังล้มใช้ [กฎการกู้คืน](README.md)

## 6. การตอบข้อผิดพลาด

| code | การตอบสนองของ client |
|---|---|
| invalid_request, unsupported_version, message_too_large | แก้ข้อความหรือใช้รุ่นที่ตรงกัน ห้ามเกิดผลข้างเคียง |
| access_denied, identity_mismatch | ปิดการเชื่อมต่อ ไม่เปิดเผยรหัสงานหรือข้อมูลผู้ใช้อื่น |
| request_conflict | รหัสเดิมแต่เนื้อหาเปลี่ยน ตรวจผู้ส่งและห้ามทำคำสั่งซ้ำ |
| stale_runtime, stale_revision, config_conflict | อ่าน Status หรือ Config ใหม่ ให้ผู้ใช้ยืนยันเจตนาปัจจุบันก่อนเปลี่ยนข้อมูล |
| busy, state_unknown | แสดงงานที่ยังค้าง ปิด Start จนทราบผลเดิม |
| engine_unavailable, unsupported_plan, storage_unavailable | แสดงข้อจำกัดจริง ให้แก้แผนหรือปลายทาง |
| journal_unavailable, config_invalid | แสดง Degraded รักษาข้อมูลเดิม เปิดทางหยุดงานที่ยืนยันได้ |
| job_not_found | ค้นงานไม่พบหรือพ้นอายุ ห้ามนำคำสั่งไปใช้กับงานปัจจุบัน |
| queue_full, timeout | อ่าน Snapshot ก่อนลองใหม่ การหมดเวลาฝั่ง client ไม่ใช่หลักฐานว่าคำสั่งถูกปฏิเสธ |

`retryable` บอกว่าติดต่อใหม่ได้หลังตรวจสถานะ ใช้ true เฉพาะ queue_full และ timeout ใน V1 ห้ามสร้างคำสั่ง Start ใหม่อัตโนมัติ ตัวอย่างเมื่อ CLI อีกตัวขอเริ่มงานระหว่าง J1

```json
{"version":1,"requestId":"C","runtimeId":"R1","revision":13,"status":"Rejected","data":null,"error":{"code":"busy","retryable":false,"jobId":"J1"}}
```
