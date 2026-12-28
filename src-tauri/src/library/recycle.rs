use super::*;

#[cfg(windows)]
#[repr(C)]
struct Info {
    cb_size: u32,
    size: i64,
    items: i64,
}

#[cfg(all(test, windows, target_pointer_width = "64"))]
#[test]
fn recycle_query_abi() {
    use std::mem::offset_of;
    assert_eq!(size_of::<Info>(), 24);
    assert_eq!(offset_of!(Info, cb_size), 0);
    assert_eq!(offset_of!(Info, size), 8);
    assert_eq!(offset_of!(Info, items), 16);
}

#[cfg(not(windows))]
pub(super) fn send(_: &Path) -> Result<()> {
    Err(RecycleBinUnavailable)
}

#[cfg(windows)]
pub(super) fn send(path: &Path) -> Result<()> {
    use std::{ffi::c_void, ptr::null_mut};
    use windows_sys::core::GUID;
    type Ptr = *mut c_void;
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: Ptr, mode: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            class: *const GUID,
            outer: Ptr,
            context: u32,
            iid: *const GUID,
            out: *mut Ptr,
        ) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(
            name: *const u16,
            bind: Ptr,
            iid: *const GUID,
            out: *mut Ptr,
        ) -> i32;
        fn SHQueryRecycleBinW(root: *const u16, info: *mut Info) -> i32;
    }
    // COM vtable positions from ShObjIdl_core.h (IUnknown, IFileOperation).
    #[repr(C)]
    struct Ops {
        unknown: [usize; 5],
        flags: unsafe extern "system" fn(Ptr, u32) -> i32,
        other: [usize; 12],
        delete: unsafe extern "system" fn(Ptr, Ptr, Ptr) -> i32,
        multiple: [usize; 2],
        perform: unsafe extern "system" fn(Ptr) -> i32,
        aborted: unsafe extern "system" fn(Ptr, *mut i32) -> i32,
    }
    struct Object(Ptr);
    impl Drop for Object {
        fn drop(&mut self) {
            // Every acquired COM interface begins with IUnknown.
            unsafe {
                let v = *self.0.cast::<*const usize>();
                let release: unsafe extern "system" fn(Ptr) -> u32 = std::mem::transmute(*v.add(2));
                release(self.0);
            }
        }
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    // Static IFileOperationProgressSink. The Shell can propose permanent
    // deletion even on a fixed drive (policy, size or a full recycle bin).
    // Veto any item without TSF_DELETE_RECYCLE_IF_POSSIBLE.
    type Simple = extern "system" fn(Ptr) -> i32;
    type Pre = extern "system" fn(Ptr, u32, Ptr, Ptr, Ptr) -> i32;
    type Post = extern "system" fn(Ptr, u32, Ptr, Ptr, Ptr, i32, Ptr) -> i32;
    #[repr(C)]
    struct Sink {
        query: unsafe extern "system" fn(Ptr, *const GUID, *mut Ptr) -> i32,
        add: extern "system" fn(Ptr) -> u32,
        release: extern "system" fn(Ptr) -> u32,
        start: Simple,
        finish: extern "system" fn(Ptr, i32) -> i32,
        rename: extern "system" fn(Ptr, u32, Ptr, Ptr) -> i32,
        renamed: extern "system" fn(Ptr, u32, Ptr, Ptr, i32, Ptr) -> i32,
        move_item: Pre,
        moved: Post,
        copy_item: Pre,
        copied: Post,
        deleting: extern "system" fn(Ptr, u32, Ptr) -> i32,
        deleted: extern "system" fn(Ptr, u32, Ptr, i32, Ptr) -> i32,
        new_item: extern "system" fn(Ptr, u32, Ptr, Ptr) -> i32,
        created: extern "system" fn(Ptr, u32, Ptr, Ptr, Ptr, u32, i32, Ptr) -> i32,
        progress: extern "system" fn(Ptr, u32, u32) -> i32,
        timers: [Simple; 3],
    }
    unsafe extern "system" fn query(this: Ptr, iid: *const GUID, out: *mut Ptr) -> i32 {
        unsafe {
            let value = ((*iid).data1 as u128) << 96
                | ((*iid).data2 as u128) << 80
                | ((*iid).data3 as u128) << 64
                | u64::from_be_bytes((*iid).data4) as u128;
            if value == 0x04b0f1a7_9490_44bc_96e1_4296a31252e2
                || value == 0x00000000_0000_0000_c000_000000000046
            {
                *out = this;
                0
            } else {
                *out = null_mut();
                0x80004002u32 as i32
            }
        }
    }
    extern "system" fn reference(_: Ptr) -> u32 {
        1
    }
    extern "system" fn noop(_: Ptr) -> i32 {
        0
    }
    extern "system" fn finish(_: Ptr, hr: i32) -> i32 {
        hr
    }
    extern "system" fn pre(_: Ptr, _: u32, _: Ptr, _: Ptr, _: Ptr) -> i32 {
        -1
    }
    extern "system" fn post(_: Ptr, _: u32, _: Ptr, _: Ptr, _: Ptr, hr: i32, _: Ptr) -> i32 {
        hr
    }
    extern "system" fn rename(_: Ptr, _: u32, _: Ptr, _: Ptr) -> i32 {
        -1
    }
    extern "system" fn renamed(_: Ptr, _: u32, _: Ptr, _: Ptr, hr: i32, _: Ptr) -> i32 {
        hr
    }
    extern "system" fn deleting(_: Ptr, flags: u32, _: Ptr) -> i32 {
        if flags & 0x80 != 0 {
            0
        } else {
            0x800704c7u32 as i32
        }
    }
    extern "system" fn deleted(_: Ptr, _: u32, _: Ptr, hr: i32, _: Ptr) -> i32 {
        hr
    }
    extern "system" fn created(
        _: Ptr,
        _: u32,
        _: Ptr,
        _: Ptr,
        _: Ptr,
        _: u32,
        hr: i32,
        _: Ptr,
    ) -> i32 {
        hr
    }
    extern "system" fn progress(_: Ptr, _: u32, _: u32) -> i32 {
        0
    }
    static SINK: &Sink = &Sink {
        query,
        add: reference,
        release: reference,
        start: noop,
        finish,
        rename,
        renamed,
        move_item: pre,
        moved: post,
        copy_item: pre,
        copied: post,
        deleting,
        deleted,
        new_item: rename,
        created,
        progress,
        timers: [noop; 3],
    };
    let raw = text(path)?;
    let raw = raw.strip_prefix(r"\\?\").unwrap_or(raw);
    if !raw.as_bytes().get(1).is_some_and(|b| *b == b':') || raw.len() >= 260 {
        return Err(RecycleBinUnavailable);
    }
    let wide: Vec<_> = raw.encode_utf16().chain([0]).collect();
    let drive = [wide[0], 58, 92, 0];
    let mut info = Info {
        cb_size: size_of::<Info>() as u32,
        size: 0,
        items: 0,
    };
    let ok = |hr: i32| {
        if hr < 0 {
            Err(RecycleBinUnavailable)
        } else {
            Ok(())
        }
    };
    // STA is confined to this thread. All COM objects drop before CoUninitialize.
    unsafe {
        if windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(drive.as_ptr()) != 3 {
            return Err(RecycleBinUnavailable);
        }
        ok(CoInitializeEx(null_mut(), 2))?;
        let _sta = Apartment;
        ok(SHQueryRecycleBinW(drive.as_ptr(), &mut info))?;
        let mut op = null_mut();
        ok(CoCreateInstance(
            &GUID::from_u128(0x3ad05575_8857_4850_9277_11b85bdb8e09),
            null_mut(),
            1,
            &GUID::from_u128(0x947aab5f_0a5c_4c13_b4d6_4bf7836fc9f8),
            &mut op,
        ))?;
        let _op = Object(op);
        let mut item = null_mut();
        ok(SHCreateItemFromParsingName(
            wide.as_ptr(),
            null_mut(),
            &GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe),
            &mut item,
        ))?;
        let _item = Object(item);
        let ops = &**op.cast::<*const Ops>();
        // FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE | FOF_NOERRORUI |
        // FOF_WANTNUKEWARNING | FOF_SILENT. Do not suppress destructive confirmation.
        ok((ops.flags)(op, 0x80000 | 0x100000 | 0x400 | 0x4000 | 4))?;
        ok((ops.delete)(op, item, (&raw const SINK).cast_mut().cast()))?;
        ok((ops.perform)(op))?;
        let mut aborted = 0;
        ok((ops.aborted)(op, &mut aborted))?;
        if aborted != 0 || exists(path)? {
            return Err(RecycleBinUnavailable);
        }
    }
    Ok(())
}
