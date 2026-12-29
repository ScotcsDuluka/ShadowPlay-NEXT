//! Opt-in DXGI / NVENC pipeline. A compatible version never implies recording readiness.
unsafe extern "C" {
    fn dl_nvenc_version(max_api: u32, api: *mut u32) -> i32;
}
pub fn negotiated_api(driver_max: u32) -> Option<u32> {
    let mut api = 0;
    // SAFETY: C++ writes a single u32 synchronously and retains no pointer.
    (unsafe { dl_nvenc_version(driver_max, &mut api) } == 0).then_some(api)
}
#[test]
fn version_ceiling() {
    assert_eq!(negotiated_api(0xcf), None);
    assert_eq!(negotiated_api(0xd0), Some(13));
    assert_eq!(negotiated_api(0xe1), Some(13));
}

#[cfg(all(test, feature = "mock-nvenc"))]
mod mock {
    use std::{ffi::c_void, ptr::null_mut};
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Request {
        abi: u32,
        size: u32,
        requested: [u32; 2],
        device: [u32; 2],
        max_api: u32,
    }
    const BASE: Request = Request {
        abi: 1,
        size: size_of::<Request>() as u32,
        requested: [7, 2],
        device: [7, 2],
        max_api: 0xd0,
    };
    unsafe extern "C" {
        fn dl_mock_open(r: *const Request, s: *mut *mut c_void) -> i32;
        fn dl_mock_submit(s: *mut c_void, id: u64) -> i32;
        fn dl_mock_drain(s: *mut c_void, id: *mut u64) -> i32;
        fn dl_mock_close(s: *mut *mut c_void) -> i32;
    }
    #[test]
    fn incompatible_request_never_allocates() {
        for (r, code) in [
            (Request { abi: 2, ..BASE }, 2),
            (Request { size: 4, ..BASE }, 2),
            (
                Request {
                    device: [7, 3],
                    ..BASE
                },
                3,
            ),
            (
                Request {
                    device: [8, 2],
                    ..BASE
                },
                3,
            ),
            (
                Request {
                    max_api: 0xc0,
                    ..BASE
                },
                4,
            ),
        ] {
            let mut s = null_mut();
            // SAFETY: valid request and writable handle slot for this call.
            assert_eq!(unsafe { dl_mock_open(&r, &mut s) }, code);
            assert!(s.is_null());
        }
    }
    #[test]
    fn stop_drains_before_release() {
        for id in 1..=100 {
            let mut s = null_mut();
            let mut released = 0;
            // SAFETY: one owner, valid output slots, no retained Rust references.
            unsafe {
                assert_eq!(dl_mock_open(&BASE, &mut s), 0);
                assert_eq!(dl_mock_submit(s, id), 0);
                assert_eq!(dl_mock_submit(s, id + 1), 5);
                assert_eq!(dl_mock_close(&mut s), 5);
                assert_eq!(dl_mock_drain(s, &mut released), 0);
                assert_eq!(released, id);
                assert_eq!(dl_mock_drain(s, &mut released), 0);
                assert_eq!(released, 0);
                assert_eq!(dl_mock_close(&mut s), 0);
                assert!(s.is_null());
                assert_eq!(dl_mock_close(&mut s), 1);
            }
        }
    }
}
#[cfg(feature = "nvenc")]
pub mod pipeline;
