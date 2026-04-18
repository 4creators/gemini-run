pub mod args;

use std::fs::File;
use std::os::windows::io::FromRawHandle;
use windows::Win32::Foundation::{BOOL, HANDLE};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
use windows::Win32::System::Pipes::{
    CreateNamedPipeW, CreatePipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows::core::PCWSTR;

pub struct ConDriver {
    pub process: std::process::Child,
    pub remote_input: std::fs::File,
    pub raw_vt_output: std::fs::File,
    pub screen_telemetry: std::fs::File,
    pub log_targets: Vec<crate::condriver::args::LogTarget>,
}

impl ConDriver {
    /// Creates a pair of anonymous pipes with the inheritance flag set to true.
    #[allow(dead_code)]
    fn create_inheritable_pipe() -> std::io::Result<(File, File)> {
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: BOOL::from(true),
        };

        let mut h_read = HANDLE::default();
        let mut h_write = HANDLE::default();

        unsafe {
            if CreatePipe(&mut h_read, &mut h_write, Some(&sa), 0).is_err() {
                return Err(std::io::Error::last_os_error());
            }

            Ok((
                File::from_raw_handle(h_read.0 as *mut _),
                File::from_raw_handle(h_write.0 as *mut _),
            ))
        }
    }

    /// Creates a Named Pipe server for screen telemetry.
    /// The pipe name follows the pattern \\.\pipe\terminal-telemetry-<unique_id>.
    #[allow(dead_code)]
    fn create_telemetry_pipe() -> std::io::Result<(File, String)> {
        let unique_id = std::process::id();
        let pipe_name = format!(r"\\.\pipe\terminal-telemetry-{}", unique_id);
        let pipe_name_wide: Vec<u16> = pipe_name.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let h_pipe = CreateNamedPipeW(
                PCWSTR(pipe_name_wide.as_ptr()),
                PIPE_ACCESS_INBOUND,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                4096,
                0,
                None,
            );

            if h_pipe.is_invalid() {
                return Err(std::io::Error::last_os_error());
            }

            Ok((File::from_raw_handle(h_pipe.0 as *mut _), pipe_name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pipe_creation() {
        let pipe = ConDriver::create_inheritable_pipe();
        assert!(
            pipe.is_ok(),
            "Failed to create inheritable pipe: {:?}",
            pipe.err()
        );

        let (read, write) = pipe.unwrap();
        drop(read);
        drop(write);
    }

    #[test]
    fn test_telemetry_pipe_creation() {
        let pipe = ConDriver::create_telemetry_pipe();
        assert!(
            pipe.is_ok(),
            "Failed to create telemetry pipe: {:?}",
            pipe.err()
        );

        let (file, name) = pipe.unwrap();
        assert!(name.contains("terminal-telemetry-"));
        drop(file);
    }
}
