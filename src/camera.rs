//! Output only, for the installed 64-bit OBS Virtual Camera DirectShow filter.
//! The caller owns the 30 Hz clock. This module never opens an input device.
#[cfg(not(all(windows, target_pointer_width = "64")))]
use anyhow::Result;

#[cfg(all(windows, target_pointer_width = "64"))]
pub use windows_camera::Camera;

#[cfg(not(all(windows, target_pointer_width = "64")))]
pub struct Camera;

#[cfg(not(all(windows, target_pointer_width = "64")))]
impl Camera {
    pub fn open() -> Result<Self> {
        anyhow::bail!("OBS Virtual Camera output requires 64-bit Windows")
    }

    pub fn publish(&mut self, _: Option<&[u8]>) -> Result<()> {
        anyhow::bail!("OBS Virtual Camera output requires 64-bit Windows")
    }

    pub fn frames(&self) -> u64 {
        0
    }
}

#[cfg(any(test, all(windows, target_pointer_width = "64")))]
mod video {
    use anyhow::{ensure, Result};
    use std::sync::atomic::{AtomicU32, Ordering};

    const WIDTH: usize = 1280;
    const HEIGHT: usize = 720;
    const PIXELS: usize = WIDTH * HEIGHT;
    const NV12: usize = PIXELS * 3 / 2;
    // OBS win-dshow shared-memory-queue ABI. Header and slot payloads start on
    // 32-byte boundaries. Slots contain a timestamp, padding, then NV12 bytes.
    const HEADER: usize = 96;
    const SLOT: usize = 32 + NV12;
    pub const SIZE: usize = HEADER + 3 * SLOT;

    #[inline(always)]
    fn luma(src: &[u8], i: usize) -> u8 {
        let y = 16829 * src[i] as i32 + 33039 * src[i + 1] as i32 + 6416 * src[i + 2] as i32;
        (16 + ((y + 32768) >> 16)) as u8
    }

    // Top-down, opaque RGBA to BT.601 limited range. Q16 coefficients, with
    // two extra fractional bits for the mean chroma of each 2x2 block.
    fn convert(src: &[u8], dst: &mut [u8]) -> Result<()> {
        ensure!(
            src.len() == PIXELS * 4,
            "Expected 1280×720 RGBA camera frame"
        );
        let (y, uv) = dst.split_at_mut(PIXELS);
        for row in 0..HEIGHT / 2 {
            for x in (0..WIDTH).step_by(2) {
                let top = row * 2 * WIDTH + x;
                let bottom = top + WIDTH;
                let (a, b) = (top * 4, bottom * 4);
                y[top] = luma(src, a);
                y[top + 1] = luma(src, a + 4);
                y[bottom] = luma(src, b);
                y[bottom + 1] = luma(src, b + 4);
                let sum = |c: usize| {
                    src[a + c] as i32
                        + src[a + 4 + c] as i32
                        + src[b + c] as i32
                        + src[b + 4 + c] as i32
                };
                let (r, g, blue) = (sum(0), sum(1), sum(2));
                let u = -9714 * r - 19070 * g + 28784 * blue;
                let v = 28784 * r - 24103 * g - 4681 * blue;
                let k = row * WIDTH + x;
                uv[k] = (128 + ((u + 131072) >> 18)) as u8;
                uv[k + 1] = (128 + ((v + 131072) >> 18)) as u8;
            }
        }
        Ok(())
    }

    pub struct Queue {
        base: *mut u8,
        pixels: Vec<u8>,
        pub frames: u64,
    }

    impl Queue {
        /// # Safety
        /// A new, zero-filled, 8-byte aligned mapping of at least SIZE writable
        /// bytes must remain mapped until after this sole producer is dropped.
        pub unsafe fn new(base: *mut u8) -> Self {
            let queue = Self {
                base,
                pixels: vec![0; NV12],
                frames: 0,
            };
            for i in 0..3 {
                queue.word(12 + i * 4, (HEADER + i * SLOT) as u32);
            }
            queue.word(28, WIDTH as u32);
            queue.word(32, HEIGHT as u32);
            // The interval is in 100 ns units. Individual timestamps are ns.
            unsafe {
                base.add(40)
                    .cast::<u64>()
                    .write_volatile((10_000_000u64 / 30).to_le())
            };
            queue.word(8, 1); // starting
            queue
        }

        fn word(&self, offset: usize, n: u32) {
            debug_assert!(offset.is_multiple_of(4) && offset < HEADER);
            // Only aligned producer-owned offsets are used. The release part
            // orders the frame copy before the consumer-visible read index.
            unsafe {
                AtomicU32::from_ptr(self.base.add(offset).cast())
                    .store(n.to_le(), Ordering::SeqCst);
            }
        }

        pub fn publish(&mut self, rgba: Option<&[u8]>, timestamp: u64) -> Result<()> {
            if let Some(src) = rgba {
                convert(src, &mut self.pixels)?;
            } else {
                ensure!(self.frames != 0, "No camera frame to repeat");
            }
            self.frames += 1;
            let index = self.frames as u32;
            // Never use an offset, frame index or size supplied by a reader.
            let at = HEADER + (index % 3) as usize * SLOT;
            self.word(0, index);
            // SAFETY: Each of the three slots is inside the owned mapping.
            // The NV12 source buffer is private and cannot alias the mapping.
            unsafe {
                self.base
                    .add(at)
                    .cast::<u64>()
                    .write_volatile(timestamp.to_le());
                std::ptr::copy_nonoverlapping(self.pixels.as_ptr(), self.base.add(at + 32), NV12);
            }
            self.word(4, index);
            self.word(8, 2); // ready
            Ok(())
        }
    }

    impl Drop for Queue {
        fn drop(&mut self) {
            self.word(8, 3); // stopping
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn nv12_uses_limited_range_and_averages_chroma() {
            let mut input = vec![255; PIXELS * 4];
            // First block has red, white, black, blue. Second is solid red.
            for (p, rgb) in [
                (0, [255, 0, 0]),
                (WIDTH, [0, 0, 0]),
                (WIDTH + 1, [0, 0, 255]),
            ] {
                input[4 * p..4 * p + 3].copy_from_slice(&rgb);
            }
            for p in [2, 3, WIDTH + 2, WIDTH + 3] {
                input[4 * p..4 * p + 3].copy_from_slice(&[255, 0, 0]);
            }
            let mut data = vec![0; NV12];
            convert(&input, &mut data).unwrap();
            assert_eq!(&data[0..4], &[81, 235, 81, 81]);
            assert_eq!(&data[WIDTH..WIDTH + 2], &[16, 41]);
            assert_eq!(&data[PIXELS..PIXELS + 4], &[147, 151, 90, 240]);
            assert_eq!(data[PIXELS - 1], 235);
            assert_eq!(&data[NV12 - 2..], &[128, 128]);
        }

        #[test]
        fn queue_layout_repeats_and_rejects_bad_frames() {
            let mut memory = vec![0u64; SIZE / 8];
            let address = memory.as_mut_ptr().cast::<u8>();
            // SAFETY: the aligned backing vector outlives the producer.
            let mut queue = unsafe { Queue::new(address) };
            let word =
                |i: usize| unsafe { u32::from_le(address.add(i).cast::<u32>().read_volatile()) };
            let wide =
                |i: usize| unsafe { u64::from_le(address.add(i).cast::<u64>().read_volatile()) };
            assert_eq!([word(8), word(24), word(28), word(32)], [1, 0, 1280, 720]);
            assert_eq!(wide(40), 333_333);
            let slots = [word(12), word(16), word(20)];
            assert_eq!(slots, [96, 1_382_528, 2_764_960]);
            assert_eq!(slots[2] as usize + 32 + NV12, SIZE);
            assert!(queue.publish(None, 0).is_err());
            assert!(queue.publish(Some(&[1, 2]), 1).is_err());
            assert_eq!(queue.frames, 0);
            // A corrupted offset field cannot redirect the producer.
            unsafe { address.add(16).cast::<u32>().write_volatile(u32::MAX) };
            let frame = vec![255; PIXELS * 4];
            for i in 1..=7 {
                queue
                    .publish((i == 1).then_some(frame.as_slice()), 111 * i)
                    .unwrap();
                let at = slots[(i % 3) as usize] as usize;
                assert_eq!([word(0), word(4), word(8)], [i as u32, i as u32, 2]);
                assert_eq!(wide(at), 111 * i);
                assert_eq!(unsafe { address.add(at + 32).read() }, 235);
                assert_eq!(unsafe { address.add(at + 31 + NV12).read() }, 128);
            }
            drop(queue);
            assert_eq!(word(8), 3);
        }
    }
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod windows_camera {
    use super::video::{Queue, SIZE};
    use anyhow::{ensure, Result};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::{null, null_mut};
    use windows_sys::core::w;
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, INVALID_HANDLE_VALUE},
        System::{
            Memory::{
                CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_WRITE,
                MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
            },
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
            Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ},
        },
    };

    struct Mapping {
        view: MEMORY_MAPPED_VIEW_ADDRESS,
        _handle: OwnedHandle,
    }

    impl Drop for Mapping {
        fn drop(&mut self) {
            // SAFETY: constructed only after successful MapViewOfFile.
            unsafe { UnmapViewOfFile(self.view) };
        }
    }

    pub struct Camera {
        // Field order matters. Signal stopping before unmapping the queue.
        queue: Queue,
        _mapping: Mapping,
        frequency: u64,
    }

    impl Camera {
        pub fn open() -> Result<Self> {
            let mut size = 0;
            // SAFETY: the registry path and name are static UTF-16 strings.
            // A size-only query checks for the installed DirectShow filter.
            let status = unsafe {
                RegGetValueW(HKEY_CLASSES_ROOT,
                    w!("CLSID\\{860BB310-5D01-11D0-BD3B-00A0C911CE86}\\Instance\\{A3FCE0F5-3493-419F-958A-ABA1250EC20B}"),
                    w!("FriendlyName"), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size)
            };
            ensure!(
                status == ERROR_SUCCESS && size > 0,
                "OBS Virtual Camera is not installed"
            );
            let mut frequency = 0;
            ensure!(
                unsafe { QueryPerformanceFrequency(&mut frequency) } != 0 && frequency > 0,
                "Camera clock unavailable"
            );

            // Creating an existing named mapping also returns a handle. Never
            // map that object or write into another producer's live session.
            let (raw, error) = unsafe {
                let raw = CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    null(),
                    PAGE_READWRITE,
                    0,
                    SIZE as u32,
                    w!("OBSVirtualCamVideo"),
                );
                (raw, GetLastError())
            };
            ensure!(!raw.is_null(), "Cannot open OBS camera (Windows {error})");
            // SAFETY: this new handle is owned, including on the conflict path.
            let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
            ensure!(
                error != ERROR_ALREADY_EXISTS,
                "OBS Virtual Camera is in use"
            );
            let view = unsafe { MapViewOfFile(handle.as_raw_handle(), FILE_MAP_WRITE, 0, 0, SIZE) };
            ensure!(
                !view.Value.is_null(),
                "Cannot map OBS camera buffer ({})",
                std::io::Error::last_os_error()
            );
            let mapping = Mapping {
                view,
                _handle: handle,
            };
            // SAFETY: a new page-backed mapping is zeroed and page-aligned. The
            // camera owns it for the entire lifetime of this queue.
            let queue = unsafe { Queue::new(mapping.view.Value.cast()) };
            Ok(Self {
                queue,
                _mapping: mapping,
                frequency: frequency as u64,
            })
        }

        pub fn publish(&mut self, rgba: Option<&[u8]>) -> Result<()> {
            let mut ticks = 0;
            ensure!(
                unsafe { QueryPerformanceCounter(&mut ticks) } != 0 && ticks >= 0,
                "Camera timestamp unavailable"
            );
            let nanoseconds = (ticks as u128 * 1_000_000_000 / self.frequency as u128) as u64;
            self.queue.publish(rgba, nanoseconds)
        }

        pub fn frames(&self) -> u64 {
            self.queue.frames
        }
    }
}
