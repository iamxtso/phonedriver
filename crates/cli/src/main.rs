use std::process::ExitCode;

use phonedriver::commands::{command, forwarded, start};

#[cfg(unix)]
#[allow(unsafe_code)]
mod alloc {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::ptr;

    const THRESHOLD: usize = 4 * 1024 * 1024;
    const PAGE: usize = 4096;

    struct Mapped;

    fn mapped(layout: Layout) -> Option<usize> {
        (layout.align() <= PAGE && layout.size() >= THRESHOLD)
            .then(|| (layout.size() + PAGE - 1) & !(PAGE - 1))
    }

    unsafe impl GlobalAlloc for Mapped {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if let Some(len) = mapped(layout) {
                let p = unsafe {
                    libc::mmap(
                        ptr::null_mut(),
                        len,
                        libc::PROT_READ | libc::PROT_WRITE,
                        libc::MAP_PRIVATE | libc::MAP_ANON,
                        -1,
                        0,
                    )
                };
                if p != libc::MAP_FAILED {
                    return p.cast();
                }
            }
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            if let Some(len) = mapped(layout) {
                unsafe {
                    libc::munmap(ptr.cast(), len);
                }
                return;
            }
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static GLOBAL: Mapped = Mapped;
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod alloc {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::ptr;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
    };

    const THRESHOLD: usize = 4 * 1024 * 1024;

    struct Mapped;

    fn mapped(layout: Layout) -> bool {
        layout.align() <= 4096 && layout.size() >= THRESHOLD
    }

    unsafe impl GlobalAlloc for Mapped {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if mapped(layout) {
                let p = unsafe {
                    VirtualAlloc(
                        ptr::null(),
                        layout.size(),
                        MEM_COMMIT | MEM_RESERVE,
                        PAGE_READWRITE,
                    )
                };
                if !p.is_null() {
                    return p.cast();
                }
            }
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            if mapped(layout) {
                unsafe {
                    VirtualFree(ptr.cast(), 0, MEM_RELEASE);
                }
                return;
            }
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static GLOBAL: Mapped = Mapped;
}

fn main() -> ExitCode {
    start(command().get_matches_from(forwarded(std::env::args_os())))
}
