use crate::services::scanner::{compute_physical_size, RawDirEntries, SeenInodes};
use std::ffi::{CString, OsStr};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const ATTR_BIT_MAP_COUNT: u16 = 5;
const FSOPT_NOFOLLOW: u64 = 0x0000_0001;
const SF_DATALESS: u32 = 0x4000_0000;

const ATTR_CMN_NAME: u32 = 0x0000_0001;
const ATTR_CMN_DEVID: u32 = 0x0000_0002;
const ATTR_CMN_OBJTYPE: u32 = 0x0000_0008;
const ATTR_CMN_FLAGS: u32 = 0x0004_0000;
const ATTR_CMN_FILEID: u32 = 0x0200_0000;
const ATTR_CMN_ERROR: u32 = 0x2000_0000;
const ATTR_CMN_RETURNED_ATTRS: u32 = 0x8000_0000;

const ATTR_FILE_LINKCOUNT: u32 = 0x0000_0001;
const ATTR_FILE_ALLOCSIZE: u32 = 0x0000_0004;
const ATTR_FILE_DATALENGTH: u32 = 0x0000_0200;

const VREG: u32 = 1;
const VDIR: u32 = 2;
const VLNK: u32 = 5;

#[repr(C)]
struct AttrList {
    bitmapcount: u16,
    reserved: u16,
    commonattr: u32,
    volattr: u32,
    dirattr: u32,
    fileattr: u32,
    forkattr: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AttributeSet {
    commonattr: u32,
    volattr: u32,
    dirattr: u32,
    fileattr: u32,
    forkattr: u32,
}

extern "C" {
    fn getattrlistbulk(
        dirfd: libc::c_int,
        attr_list: *mut AttrList,
        attr_buf: *mut libc::c_void,
        attr_buf_size: libc::size_t,
        options: u64,
    ) -> libc::c_int;
}

struct FdGuard(libc::c_int);

impl Drop for FdGuard {
    fn drop(&mut self) {
        if self.0 >= 0 {
            unsafe {
                libc::close(self.0);
            }
        }
    }
}

#[inline]
fn read_u32_ne(buf: &[u8], off: usize) -> Option<u32> {
    let bytes: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_ne_bytes(bytes))
}

#[inline]
fn read_i32_ne(buf: &[u8], off: usize) -> Option<i32> {
    let bytes: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(i32::from_ne_bytes(bytes))
}

#[inline]
fn read_u64_ne(buf: &[u8], off: usize) -> Option<u64> {
    let bytes: [u8; 8] = buf.get(off..off + 8)?.try_into().ok()?;
    Some(u64::from_ne_bytes(bytes))
}

#[inline]
fn read_i64_ne(buf: &[u8], off: usize) -> Option<i64> {
    let bytes: [u8; 8] = buf.get(off..off + 8)?.try_into().ok()?;
    Some(i64::from_ne_bytes(bytes))
}

fn default_attr_list() -> AttrList {
    AttrList {
        bitmapcount: ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: ATTR_CMN_RETURNED_ATTRS
            | ATTR_CMN_ERROR
            | ATTR_CMN_NAME
            | ATTR_CMN_DEVID
            | ATTR_CMN_OBJTYPE
            | ATTR_CMN_FLAGS
            | ATTR_CMN_FILEID,
        volattr: 0,
        dirattr: 0,
        fileattr: ATTR_FILE_LINKCOUNT | ATTR_FILE_ALLOCSIZE | ATTR_FILE_DATALENGTH,
        forkattr: 0,
    }
}

struct ParsedEntry<'a> {
    name_bytes: &'a [u8],
    dev_id: i32,
    obj_type: u32,
    cmn_flags: u32,
    file_id: u64,
    link_count: u32,
    alloc_size: u64,
    data_len: u64,
}

#[inline]
fn parse_entry<'a>(entry: &'a [u8]) -> Option<ParsedEntry<'a>> {
    let mut cursor: usize = 4;
    let returned = AttributeSet {
        commonattr: read_u32_ne(entry, cursor)?,
        volattr: read_u32_ne(entry, cursor + 4)?,
        dirattr: read_u32_ne(entry, cursor + 8)?,
        fileattr: read_u32_ne(entry, cursor + 12)?,
        forkattr: read_u32_ne(entry, cursor + 16)?,
    };
    cursor += 20;

    if (returned.commonattr & ATTR_CMN_ERROR) != 0 {
        let entry_err = read_u32_ne(entry, cursor)?;
        cursor += 4;
        if entry_err != 0 {
            return None;
        }
    }

    let mut name_bytes: &[u8] = &[];
    if (returned.commonattr & ATTR_CMN_NAME) != 0 {
        let ref_pos = cursor;
        let data_off = read_i32_ne(entry, cursor)?;
        let data_len = read_u32_ne(entry, cursor + 4)? as usize;
        cursor += 8;

        if data_off >= 0 {
            let start = ref_pos + (data_off as usize);
            let end = start.saturating_add(data_len);
            if end <= entry.len() && data_len > 0 {
                let raw_slice = &entry[start..end];
                name_bytes = match raw_slice.iter().position(|&b| b == 0) {
                    Some(nul_pos) => &raw_slice[..nul_pos],
                    None => raw_slice,
                };
            }
        }
    }

    let dev_id = if (returned.commonattr & ATTR_CMN_DEVID) != 0 {
        let v = read_i32_ne(entry, cursor)?;
        cursor += 4;
        v
    } else {
        0
    };

    let obj_type = if (returned.commonattr & ATTR_CMN_OBJTYPE) != 0 {
        let v = read_u32_ne(entry, cursor)?;
        cursor += 4;
        v
    } else {
        0
    };

    let cmn_flags = if (returned.commonattr & ATTR_CMN_FLAGS) != 0 {
        let v = read_u32_ne(entry, cursor)?;
        cursor += 4;
        v
    } else {
        0
    };

    let file_id = if (returned.commonattr & ATTR_CMN_FILEID) != 0 {
        let v = read_u64_ne(entry, cursor)?;
        cursor += 8;
        v
    } else {
        0
    };

    let link_count = if (returned.fileattr & ATTR_FILE_LINKCOUNT) != 0 {
        let v = read_u32_ne(entry, cursor)?;
        cursor += 4;
        v
    } else {
        1
    };

    let alloc_size = if (returned.fileattr & ATTR_FILE_ALLOCSIZE) != 0 {
        let v = read_i64_ne(entry, cursor)?.max(0) as u64;
        cursor += 8;
        v
    } else {
        0
    };

    let data_len = if (returned.fileattr & ATTR_FILE_DATALENGTH) != 0 {
        read_i64_ne(entry, cursor)?.max(0) as u64
    } else {
        0
    };

    if name_bytes.is_empty() || name_bytes == b"." || name_bytes == b".." {
        return None;
    }

    Some(ParsedEntry {
        name_bytes,
        dev_id,
        obj_type,
        cmn_flags,
        file_id,
        link_count,
        alloc_size,
        data_len,
    })
}

fn iterate_bulk<F>(dir_path: &Path, seen: &SeenInodes, mut on_entry: F) -> Result<(), ()>
where
    F: FnMut(ParsedEntry<'_>),
{
    let c_path = CString::new(dir_path.as_os_str().as_bytes()).map_err(|_| ())?;
    let raw_fd = unsafe {
        libc::open(
            c_path.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if raw_fd < 0 {
        let err = std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(0);
        if err == libc::EACCES
            || err == libc::EPERM
            || err == libc::ENOENT
            || err == libc::ENOTDIR
        {
            seen.record_skipped();
            return Ok(());
        }
        return Err(());
    }
    let fd = FdGuard(raw_fd);
    let mut attr_list = default_attr_list();
    let mut aligned_buf = vec![0u64; 8192];
    let buf_size = aligned_buf.len() * std::mem::size_of::<u64>();

    loop {
        let ret = unsafe {
            getattrlistbulk(
                fd.0,
                &mut attr_list,
                aligned_buf.as_mut_ptr() as *mut libc::c_void,
                buf_size,
                FSOPT_NOFOLLOW,
            )
        };

        if ret < 0 {
            let err = std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or(0);
            if err == libc::EINTR {
                continue;
            }
            if err == libc::EACCES || err == libc::EPERM {
                seen.record_skipped();
                return Ok(());
            }
            return Err(());
        }

        if ret == 0 {
            break;
        }

        let byte_buf: &[u8] = unsafe {
            std::slice::from_raw_parts(aligned_buf.as_ptr() as *const u8, buf_size)
        };
        let mut entry_offset: usize = 0;

        for _ in 0..ret {
            let Some(entry_len_u32) = read_u32_ne(byte_buf, entry_offset) else {
                break;
            };
            let entry_len = entry_len_u32 as usize;
            if entry_len < 24 || entry_offset + entry_len > byte_buf.len() {
                break;
            }

            let entry = &byte_buf[entry_offset..entry_offset + entry_len];
            entry_offset += entry_len;

            if let Some(parsed) = parse_entry(entry) {
                on_entry(parsed);
            } else {
                seen.record_skipped();
            }
        }
    }

    Ok(())
}

pub fn read_dir_bulk(dir_path: &Path, seen: &SeenInodes) -> Result<RawDirEntries, ()> {
    let mut result = RawDirEntries {
        subdirs: Vec::new(),
        files: Vec::new(),
    };

    iterate_bulk(dir_path, seen, |entry| {
        let name = String::from_utf8_lossy(entry.name_bytes).into_owned();
        if entry.obj_type == VDIR {
            if !super::should_skip_child_dir(dir_path, &name) {
                let child_path = dir_path.join(&name);
                result.subdirs.push((name, child_path, false));
            }
        } else if entry.obj_type == VLNK {
            let child_path = dir_path.join(&name);
            let points_to_dir = fs::metadata(&child_path).map(|m| m.is_dir()).unwrap_or(false);
            result.files.push((name, 0, true, points_to_dir));
        } else if entry.obj_type == VREG {
            let is_dataless = (entry.cmn_flags & SF_DATALESS) != 0;
            let mut size = compute_physical_size(entry.alloc_size, entry.data_len, is_dataless);
            if size > 0
                && entry.link_count > 1
                && entry.file_id != 0
                && !seen.check_and_insert(entry.dev_id as u64, entry.file_id)
            {
                size = 0;
            }
            result.files.push((name, size, false, false));
        }
    })?;

    Ok(result)
}

pub fn read_dir_size_only_bulk(
    dir_path: &Path,
    seen: &SeenInodes,
) -> Result<(u64, Vec<PathBuf>, usize), ()> {
    let mut direct_bytes: u64 = 0;
    let mut subdirs: Vec<PathBuf> = Vec::new();
    let mut item_count: usize = 0;

    iterate_bulk(dir_path, seen, |entry| {
        item_count += 1;
        if entry.obj_type == VDIR {
            if let Ok(name_str) = std::str::from_utf8(entry.name_bytes) {
                if !super::should_skip_child_dir(dir_path, name_str) {
                    subdirs.push(dir_path.join(name_str));
                }
            } else {
                let os_name = OsStr::from_bytes(entry.name_bytes);
                let lossy = os_name.to_string_lossy();
                if !super::should_skip_child_dir(dir_path, &lossy) {
                    subdirs.push(dir_path.join(os_name));
                }
            }
        } else if entry.obj_type == VREG {
            let is_dataless = (entry.cmn_flags & SF_DATALESS) != 0;
            let mut size = compute_physical_size(entry.alloc_size, entry.data_len, is_dataless);
            if size > 0
                && entry.link_count > 1
                && entry.file_id != 0
                && !seen.check_and_insert(entry.dev_id as u64, entry.file_id)
            {
                size = 0;
            }
            direct_bytes = direct_bytes.saturating_add(size);
        }
    })?;

    Ok((direct_bytes, subdirs, item_count))
}
