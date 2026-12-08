//! Machine-wide, nonblocking ownership of local Windows directory objects.
use std::{
    ffi::{OsStr, c_void},
    fs::{File, OpenOptions},
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Component, Path, PathBuf, Prefix},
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
    fn GetFinalPathNameByHandleW(file: Handle, name: *mut u16, size: u32, flags: u32) -> u32;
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
fn open_directory(path: &Path, follow: bool) -> io::Result<File> {
    // Metadata-only opens do not participate in Win32 share-access checks.
    // FILE_TRAVERSE makes the deny-delete share effective without requesting writes.
    const FILE_TRAVERSE: u32 = 0x20;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let flags = if follow {
        BACKUP_SEMANTICS
    } else {
        BACKUP_SEMANTICS | OPEN_REPARSE_POINT
    };
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES | FILE_TRAVERSE)
        .share_mode(3) // allow read/write, deny moving the directory while granted
        .custom_flags(flags)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_dir() || (!follow && meta.file_attributes() & 0x400 != 0) {
        return Err(io::Error::other(
            "expected an ordinary directory in the resolved grant",
        ));
    }
    Ok(file)
}

pub(super) fn acquire(path: &Path, locks: &mut Vec<File>) -> io::Result<PathBuf> {
    let directory = open_directory(path, true)?;
    let mut name = vec![0u16; 32768];
    const VOLUME_NAME_GUID: u32 = 1;
    // SAFETY: the owned handle is live and name has the advertised capacity.
    let n = unsafe {
        GetFinalPathNameByHandleW(
            directory.as_raw_handle(),
            name.as_mut_ptr(),
            name.len() as u32,
            VOLUME_NAME_GUID,
        )
    } as usize;
    if n == 0 {
        return Err(io::Error::last_os_error());
    }
    if n >= name.len() {
        return Err(io::Error::other(
            "resolved Windows grant path exceeds limit",
        ));
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&name[..n]));
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(io::Error::other("missing volume GUID"));
    };
    if !matches!(prefix.kind(),Prefix::Verbatim(p) if p.to_string_lossy().starts_with("Volume{"))
        || parts.next() != Some(Component::RootDir)
    {
        return Err(io::Error::other(
            "Windows grants require a normalized local volume",
        ));
    }
    // Start with the physical volume root. SUBST drives, case aliases and
    // junctions must never shorten the set of ancestors held by the owner.
    let mut root_name: Vec<_> = prefix.as_os_str().encode_wide().collect();
    root_name.extend([92, 0]);
    // SAFETY: root_name is a NUL-terminated volume root.
    if !matches!(unsafe { GetDriveTypeW(root_name.as_ptr()) }, 2 | 3 | 5 | 6) {
        return Err(io::Error::other("Windows grants require a local volume"));
    }
    let mut current = PathBuf::from(std::ffi::OsString::from_wide(
        &root_name[..root_name.len() - 1],
    ));
    let mut components = parts.peekable();
    lock(&current, components.peek().is_none(), locks)?;
    while let Some(part) = components.next() {
        let Component::Normal(child) = part else {
            return Err(io::Error::other("invalid volume path"));
        };
        current.push(child);
        lock(&current, components.peek().is_none(), locks)?;
    }
    Ok(current)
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

fn lock(ancestor: &Path, exclusive: bool, locks: &mut Vec<File>) -> io::Result<()> {
    let directory = open_directory(ancestor, false)?;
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
