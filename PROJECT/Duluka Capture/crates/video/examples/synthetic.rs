use duluka_video::pipeline::*;
fn main() -> Result<()> {
    for d in displays()? {
        println!(
            "display {:016X} {} {}x{} rotation {} {:?}",
            d.luid,
            d.output,
            d.width,
            d.height,
            d.rotation,
            d.validate()
        );
    }
    let ids = nvidia_luids()?;
    assert!(!ids.is_empty());
    for luid in ids {
        println!("adapter {luid:016X}");
        let mut pipe = Pipeline::new(luid, 640, 360)?;
        let mut total = 0;
        for i in 0..60 {
            let packet = pipe.synthetic(i)?;
            assert_eq!(packet.pts, duluka_session::ticks(i.into(), 30)?);
            assert!(
                packet.bytes.starts_with(&[0, 0, 0, 1]) || packet.bytes.starts_with(&[0, 0, 1])
            );
            if i == 0 {
                for kind in [7, 8, 5] {
                    assert!(
                        packet
                            .bytes
                            .windows(4)
                            .any(|w| w[..3] == [0, 0, 1] && w[3] & 31 == kind)
                    );
                }
            }
            total += packet.bytes.len();
        }
        pipe.close()?;
        println!("60 packets, {total} bytes, timestamps and SPS/PPS/IDR ok");
    }
    Ok(())
}
