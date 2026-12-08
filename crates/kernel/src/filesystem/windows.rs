//! Machine-wide, nonblocking ownership of local Windows directory objects.
use std::{
    ffi::{OsStr, c_void},
    fs::{File, OpenOptions},
    io,
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Component, Path, Prefix},
    ptr,
};

type Handle = *mut c_void;
#[repr(C)]
#[derive(Default)]
struct FileIdInfo {
    volume: u64,
    id: [u8; 16],
}
#[repr(C)]
struct SecurityAttributes {
    size: u32,
    descriptor: Handle,
    inherit: i32,
}
// These signatures and repr(C) layouts mirror the Windows SDK. Keeping the
// bindings here allows the qualified engine to retain its exact dependency lock.
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetFileInformationByHandleEx(file: Handle, class: i32, buffer: Handle, size: u32) -> i32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn CreateNamedPipeW(
        name: *const u16,
        access: u32,
        mode: u32,
        instances: u32,
        out_size: u32,
        in_size: u32,
        timeout: u32,
        security: *const SecurityAttributes,
    ) -> Handle;
    fn LocalFree(memory: Handle) -> Handle;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        sddl: *const u16,
        revision: u32,
        descriptor: *mut Handle,
        size: *mut u32,
    ) -> i32;
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}
fn check_volume(path: &Path) -> io::Result<()> {
    let letter = match path.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(c) | Prefix::VerbatimDisk(c) => Some(c),
            _ => None,
        },
        _ => None,
    }
    .ok_or_else(|| io::Error::other("Windows grants require a local drive"))?;
    let drive = [u16::from(letter), 58, 92, 0];
    // SAFETY: drive is a live, NUL-terminated drive root.
    match unsafe { GetDriveTypeW(drive.as_ptr()) } {
        2 | 3 | 5 | 6 => Ok(()), // removable, fixed, CD-ROM, RAM disk
        _ => Err(io::Error::other("Windows grants require a local drive")),
    }
}
struct Descriptor(Handle);
impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: the SDDL conversion returned this LocalAlloc allocation.
        unsafe { LocalFree(self.0) };
    }
}
fn ownership_pipe(identity: &FileIdInfo, exclusive: bool) -> io::Result<OwnedHandle> {
    let name = format!(
        r"\\.\pipe\fastgentic.fs.v1.{:016x}.{:032x}",
        identity.volume,
        u128::from_be_bytes(identity.id)
    );
    let name = wide(OsStr::new(&name));
    // Authenticated local principals may create additional *server instances*.
    // The pipe carries no data. No handle accepts client connections or performs impersonation.
    let acl = wide(OsStr::new("D:P(A;;0x12008d;;;AU)(A;;GA;;;SY)(A;;GA;;;BA)"));
    let mut raw = ptr::null_mut();
    // SAFETY: acl is NUL-terminated; raw receives the owned descriptor.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            acl.as_ptr(),
            1,
            &mut raw,
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let descriptor = Descriptor(raw);
    let security = SecurityAttributes {
        size: size_of::<SecurityAttributes>() as u32,
        descriptor: descriptor.0,
        inherit: 0,
    };
    const INBOUND: u32 = 1;
    const FIRST_INSTANCE: u32 = 0x0008_0000;
    const REJECT_REMOTE_CLIENTS: u32 = 8;
    let (access, count) = if exclusive {
        (INBOUND | FIRST_INSTANCE, 1)
    } else {
        (INBOUND, 255)
    };
    // SAFETY: the name and descriptor are valid for the call. Windows atomically
    // checks first-instance and instance capacity, and closes the instance on exit.
    let pipe = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            access,
            REJECT_REMOTE_CLIENTS,
            count,
            0,
            0,
            0,
            &security,
        )
    };
    if pipe == (-1isize as Handle) {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful CreateNamedPipeW returned sole ownership of this handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(pipe) })
}

pub(super) fn lock(ancestor: &Path, exclusive: bool, locks: &mut Vec<File>) -> io::Result<()> {
    // A drive prefix on its own (e.g. C:) denotes a per-process working
    // directory. Rust includes it after the actual root in verbatim ancestors.
    if ancestor.parent().is_none() && ancestor.as_os_str().encode_wide().last() == Some(58) {
        return Ok(());
    }
    check_volume(ancestor)?;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let directory = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(3) // allow read/write, deny moving the directory while granted
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(ancestor)?;
    let mut identity = FileIdInfo::default();
    const FILE_ID_INFO_CLASS: i32 = 18;
    // SAFETY: directory is open, the writable buffer has the SDK's FILE_ID_INFO layout.
    if unsafe {
        GetFileInformationByHandleEx(
            directory.as_raw_handle(),
            FILE_ID_INFO_CLASS,
            (&raw mut identity).cast(),
            size_of::<FileIdInfo>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    if identity.id == [0; 16] {
        return Err(io::Error::other("missing stable Windows file identity"));
    }
    let gate = ownership_pipe(&identity, exclusive)?;
    locks.push(directory);
    locks.push(File::from(gate));
    Ok(())
}
