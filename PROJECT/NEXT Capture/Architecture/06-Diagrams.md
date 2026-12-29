# 06 · เส้นทางคำสั่งและการอัด

[ภาพรวม](README.md) · [Roadmap](05-Roadmap.md)

## ช่องทางการติดต่อ

เส้นทึบเป็นเส้นทางหลัก เส้นประเป็นทางเลือกเมื่อเปิดสิทธิ์โดยตรง ลูกศรสองทางรวมทั้งคำสั่งและการส่งสถานะกลับ

```mermaid
flowchart TB
 UI["NEXT Overlay · หน้า UI"] <--> C["NEXT Container · ศูนย์กลางข้อมูลและการสื่อสาร"]
 H["NEXT Helper / NEXT Backend"] <--> C
 C <--> N["NEXT Capture · Rust Controller"]
 UI <-.-> N
 H <-.-> N
 N <-->|IPC| D["Duluka Capture · Rust Core"]
```

## ภายใน Duluka Capture

ทุกส่วนในแผนภาพนี้ใช้ Rust ยกเว้นตัวเชื่อม NVIDIA NVENC SDK ซึ่งใช้ C++ ดู [สัญญา C ABI](03-Engines-and-Media.md)

```mermaid
flowchart TD
 D[Duluka Capture] --> S[RecordingSession · ID / Clock / State]
 S --> T[Monitor ID / Adapter LUID / Output]
 T --> V[Video Source Manager]
 V --> A[Desktop DXGI / Verified WGC]
 V --> B[Exclusive เมื่อผ่านการตรวจ]
 A --> R[Frame Router]
 B --> R
 R --> F[Composition Surface]
 F --> E[Encoder Manager · Rust]
 E -->|C ABI · GPU Texture| N[NVIDIA NVENC H.264 · C++]
 N -->|C ABI · H.264| P[Encoded Packet Sink · Rust]
 S --> M[Audio Manager]
 M --> W[System Audio WASAPI]
 M --> I[Microphone WASAPI]
 W --> AAC[Native AAC]
 I --> AAC
 P --> X[Session MP4 Muxer]
 AAC --> X
 S -->|Timeline| X
 X --> Y[Finalize / Recovery]
 Y --> Z[Media Verification]
 Z --> O[Saved / Partial / Failed / Cancelled / Unverified]
```

## สั่งจากหน้า UI ผ่าน Container

```mermaid
sequenceDiagram
 participant U as NEXT Overlay UI
 participant C as NEXT Container
 participant N as NEXT Capture
 participant D as Duluka Capture
 U->>C: Start requestId + configRevision
 C->>N: Start ด้วย requestId เดิม
 N-->>C: Accepted + jobId
 C-->>U: Preparing
 N->>D: Start jobId + resolved plan
 D-->>N: sessionId + first frame + actual
 N-->>C: Recording + revision
 C-->>U: Recording + elapsed time
 U->>C: Stop jobId
 C->>N: Stop jobId
 N->>D: Stop sessionId
 D-->>N: Drain / Finalize / Verify / Result
 N-->>C: Result + jobId
 C-->>U: แสดงผลครั้งเดียว
```

เมื่อใช้เส้นทางตรง NEXT Capture ยังกระจายสถานะให้ Container ตาม revision เดิม หากขาดการติดต่อให้เรียก Snapshot ก่อนตัดสินใจ ดู [วงจรงาน](02-Session-Lifecycle.md) และ [การเชื่อมระบบ](04-Integration.md)
