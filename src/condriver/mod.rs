pub mod args;
pub mod cli;

use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::thread;
use std::time::{Duration, Instant};
use regex::Regex;

use windows::Win32::Foundation::{HANDLE, CloseHandle, S_OK};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
use windows::Win32::System::Pipes::{
    CreateNamedPipeW, CreatePipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows::Win32::System::Console::{COORD, HPCON, ClosePseudoConsole};
use windows::Win32::System::Threading::{
    CreateProcessW, STARTUPINFOEXW, PROCESS_INFORMATION, STARTUPINFOW,
    EXTENDED_STARTUPINFO_PRESENT, CREATE_UNICODE_ENVIRONMENT,
    UpdateProcThreadAttribute, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    DeleteProcThreadAttributeList,
};
use windows::core::{PCWSTR, PWSTR};
use tracelogging::define_provider;

const PROC_THREAD_ATTRIBUTE_HANDLE_LIST: usize = 0x00020002;
const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 0x00020016;

define_provider!(
    CONDRIVER_PROVIDER,
    "JB.4creators.ConDriver.Driver",
    id("b3a20822-1d54-472b-810a-b33df0115008")
);

pub struct ConDriver {
    pub process_handle: HANDLE,
    pub thread_handle: HANDLE,
    pub remote_input: std::fs::File,
    pub raw_vt_output: std::fs::File,
    pub screen_telemetry: std::fs::File,
    pub log_targets: Vec<crate::condriver::args::LogTarget>,
    pub internal_accumulator: String,
    pub memory_log: Vec<String>,
    pub hpcon: Option<HPCON>,
}

impl ConDriver {
    pub fn spawn_conpty(
        _open_console_path: &str,
        target_cmd: &str,
        target_args: &[String],
        log_targets: Vec<crate::condriver::args::LogTarget>,
    ) -> std::io::Result<Self> {
        static INIT_PROVIDER: std::sync::Once = std::sync::Once::new();
        INIT_PROVIDER.call_once(|| unsafe {
            CONDRIVER_PROVIDER.register();
        });

        // 1. Create the standard inheritable pipes for ConPTY Input/Output.
        let (input_read, input_write) = Self::create_inheritable_pipe()?;
        let (output_read, output_write) = Self::create_inheritable_pipe()?;
        let (telemetry_read, pipe_name) = Self::create_telemetry_pipe()?;

        let mut h_pc = HPCON::default();
        let size = COORD { X: 120, Y: 30 }; 
        
        let pipe_name_wide: Vec<u16> = pipe_name.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe extern "system" {
            fn ConptyCreatePseudoConsoleEx(
                size: COORD,
                hInput: HANDLE,
                hOutput: HANDLE,
                dwFlags: u32,
                driverPipeName: PCWSTR,
                phPC: *mut HPCON,
            ) -> windows::core::HRESULT;
        }

        let hr = unsafe {
            ConptyCreatePseudoConsoleEx(
                size,
                HANDLE(input_read.as_raw_handle() as *mut _),
                HANDLE(output_write.as_raw_handle() as *mut _),
                0, 
                PCWSTR(pipe_name_wide.as_ptr()),
                &mut h_pc,
            )
        };
        
        if hr != S_OK {
            return Err(std::io::Error::new(std::io::ErrorKind::Other, format!("ConptyCreatePseudoConsoleEx failed: {:?}", hr)));
        }

        let mut full_cmd = target_cmd.to_string();
        for arg in target_args {
            full_cmd.push(' ');
            if arg.contains(' ') {
                full_cmd.push('"');
                full_cmd.push_str(arg);
                full_cmd.push('"');
            } else {
                full_cmd.push_str(arg);
            }
        }
        let mut cmd_line_vec: Vec<u16> = full_cmd.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let mut size: usize = 0;
            let _ = InitializeProcThreadAttributeList(Some(LPPROC_THREAD_ATTRIBUTE_LIST(std::ptr::null_mut())), 1, None, &mut size);
            let mut lp_attribute_list_buffer = vec![0u8; size];
            let lp_attribute_list = LPPROC_THREAD_ATTRIBUTE_LIST(lp_attribute_list_buffer.as_mut_ptr() as *mut _);
            InitializeProcThreadAttributeList(Some(lp_attribute_list), 1, None, &mut size)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, format!("InitializeProcThreadAttributeList failed: {}", e)))?;

            UpdateProcThreadAttribute(
                lp_attribute_list,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
                Some(h_pc.0 as *mut _),
                std::mem::size_of::<HPCON>(),
                None,
                None,
            ).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, format!("UpdateProcThreadAttribute failed: {}", e)))?;

            let si_ex = STARTUPINFOEXW {
                StartupInfo: STARTUPINFOW {
                    cb: std::mem::size_of::<STARTUPINFOEXW>() as u32,
                    ..Default::default()
                },
                lpAttributeList: lp_attribute_list,
            };

            let mut pi = PROCESS_INFORMATION::default();

            CreateProcessW(
                None,
                Some(PWSTR(cmd_line_vec.as_mut_ptr())),
                None,
                None,
                false, 
                EXTENDED_STARTUPINFO_PRESENT,
                None,
                None,
                &si_ex.StartupInfo,
                &mut pi,
            ).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, format!("CreateProcessW failed: {}", e)))?;

            DeleteProcThreadAttributeList(lp_attribute_list);

            drop(input_read);
            drop(output_write);

            let driver = ConDriver {
                process_handle: pi.hProcess,
                thread_handle: pi.hThread,
                remote_input: input_write,
                raw_vt_output: output_read,
                screen_telemetry: telemetry_read,
                log_targets,
                internal_accumulator: String::new(),
                memory_log: Vec::new(),
                hpcon: Some(h_pc),
            };

            tracelogging::write_event!(
                CONDRIVER_PROVIDER,
                "ConDriver_Spawn",
                str8("target_cmd", target_cmd),
                str8("pipe_name", pipe_name.as_str())
            );

            driver.spawn_output_drainer();

            Ok(driver)
        }
    }

    /// Spawns OpenConsole.exe with the specified command and arguments.
    pub fn spawn(
        open_console_path: &str,
        target_cmd: &str,
        target_args: &[String],
        log_targets: Vec<crate::condriver::args::LogTarget>,
    ) -> std::io::Result<Self> {
        static INIT_PROVIDER: std::sync::Once = std::sync::Once::new();
        INIT_PROVIDER.call_once(|| unsafe {
            CONDRIVER_PROVIDER.register();
        });

        let (input_read, input_write) = Self::create_inheritable_pipe()?;
        let (output_read, output_write) = Self::create_inheritable_pipe()?;
        let (telemetry_read, pipe_name) = Self::create_telemetry_pipe()?;

        let server_handle = input_read.as_raw_handle();
        let signal_handle = output_write.as_raw_handle();

        let full_cmd = Self::format_command_line(
            open_console_path,
            server_handle as usize,
            signal_handle as usize,
            &pipe_name,
            target_cmd,
            target_args,
        );

        let mut cmd_line_vec: Vec<u16> = full_cmd.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let mut size: usize = 0;
            let _ = InitializeProcThreadAttributeList(Some(LPPROC_THREAD_ATTRIBUTE_LIST(std::ptr::null_mut())), 1, None, &mut size);
            let mut lp_attribute_list_buffer = vec![0u8; size];
            let lp_attribute_list = LPPROC_THREAD_ATTRIBUTE_LIST(lp_attribute_list_buffer.as_mut_ptr() as *mut _);
            InitializeProcThreadAttributeList(Some(lp_attribute_list), 1, None, &mut size)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, format!("InitializeProcThreadAttributeList failed: {}", e)))?;

            let mut handles = [input_read.as_raw_handle() as isize, output_write.as_raw_handle() as isize];
            UpdateProcThreadAttribute(
                lp_attribute_list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                Some(handles.as_mut_ptr() as *mut _),
                handles.len() * std::mem::size_of::<isize>(),
                None,
                None,
            ).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, format!("UpdateProcThreadAttribute failed: {}", e)))?;

            let si_ex = STARTUPINFOEXW {
                StartupInfo: STARTUPINFOW {
                    cb: std::mem::size_of::<STARTUPINFOEXW>() as u32,
                    ..Default::default()
                },
                lpAttributeList: lp_attribute_list,
            };

            let mut pi = PROCESS_INFORMATION::default();

            CreateProcessW(
                None,
                Some(PWSTR(cmd_line_vec.as_mut_ptr())),
                None,
                None,
                true,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                None,
                None,
                &si_ex.StartupInfo,
                &mut pi,
            ).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, format!("CreateProcessW failed: {}", e)))?;

            // Close child-side handles in parent process after spawning
            drop(input_read);
            drop(output_write);
            
            DeleteProcThreadAttributeList(lp_attribute_list);

            let driver = ConDriver {
                process_handle: pi.hProcess,
                thread_handle: pi.hThread,
                remote_input: input_write,
                raw_vt_output: output_read,
                screen_telemetry: telemetry_read,
                log_targets,
                internal_accumulator: String::new(),
                memory_log: Vec::new(),
                hpcon: None,
            };

            tracelogging::write_event!(
                CONDRIVER_PROVIDER,
                "ConDriver_Spawn",
                str8("target_cmd", target_cmd),
                str8("pipe_name", pipe_name.as_str())
            );

            driver.spawn_output_drainer();

            Ok(driver)
        }
    }

    /// Spawns a background thread that continuously reads from raw_vt_output
    /// and writes it to std::io::stdout (only if LogTarget::Console is active)
    /// to prevent the child process from blocking.
    pub fn spawn_output_drainer(&self) {
        let mut output = self.raw_vt_output.try_clone().expect("Failed to clone raw_vt_output");
        let mut input = self.remote_input.try_clone().ok();
        let has_console = self.log_targets.contains(&crate::condriver::args::LogTarget::Console);

        thread::spawn(move || {
            tracelogging::write_event!(
                CONDRIVER_PROVIDER,
                "ConDriver_VtOutputDrainSpawn"
            );

            let mut buffer = [0u8; 4096];
            loop {
                match output.read(&mut buffer) {
                    Ok(0) => break, // EOF
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buffer[..n]).to_string();
                        let n_u32 = n as u32;

                        tracelogging::write_event!(
                            CONDRIVER_PROVIDER,
                            "ConDriver_VtOutputDrainRead",
                            u32("bytes_read", &n_u32),
                            str8("payload", chunk.as_str())
                        );

                        // Handshake: OpenConsole's VtIo sends device attribute queries to determine our capabilities.
                        // If we don't reply to DA1, OpenConsole blocks for 3000ms inside `WaitUntilDA1` during boot.
                        // We intercept these requests and send standard Windows Terminal capabilities responses
                        // to instantly unblock OpenConsole's boot process and enable advanced TUI features.
                        if let Some(ref mut in_pipe) = input {
                            // DA1 (Primary Device Attributes)
                            if chunk.contains("\x1b[c") || chunk.contains("\x1b[0c") {
                                // WT Response: VT220+, Sixel, Selective Erase, Soft Fonts, Color, Rect operations, etc.
                                let _ = in_pipe.write_all(b"\x1b[?61;4;6;7;14;21;22;23;24;28;32;42;52c");
                                let _ = in_pipe.flush();
                            }
                            // DA2 (Secondary Device Attributes)
                            if chunk.contains("\x1b[>c") || chunk.contains("\x1b[>0c") {
                                // WT Response: VT100 terminal, version 10 (1.0), PC Keyboard.
                                let _ = in_pipe.write_all(b"\x1b[>0;10;1c");
                                let _ = in_pipe.flush();
                            }
                            // DA3 (Tertiary Device Attributes)
                            if chunk.contains("\x1b[=c") || chunk.contains("\x1b[=0c") {
                                // WT Response: Terminal unit identification code (all zeros).
                                let _ = in_pipe.write_all(b"\x1bP!|00000000\x1b\\");
                                let _ = in_pipe.flush();
                            }
                            // VT52 Identify
                            if chunk.contains("\x1bZ") {
                                // WT Response: Emulating VT52
                                let _ = in_pipe.write_all(b"\x1b/Z");
                                let _ = in_pipe.flush();
                            }
                        }

                        if has_console {
                            let _ = std::io::stdout().write_all(&buffer[..n]);
                            let _ = std::io::stdout().flush();
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }
    /// Waits for the prompt to appear in the screen telemetry.
    pub fn wait_for_idle(&mut self, prompt_regex: &str, timeout: Duration) -> std::io::Result<String> {
        let start = Instant::now();
        let re = Regex::new(prompt_regex)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("Invalid regex: {}", e)))?;
        let mut buffer = [0u8; 4096];

        loop {
            if start.elapsed() >= timeout {
                return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "Timeout waiting for prompt"));
            }

            let mut bytes_avail = 0;
            let peek_result = unsafe {
                windows::Win32::System::Pipes::PeekNamedPipe(
                    HANDLE(self.screen_telemetry.as_raw_handle() as *mut _),
                    None,
                    0,
                    None,
                    Some(&mut bytes_avail),
                    None,
                )
            };

            if peek_result.is_ok() && bytes_avail > 0 {
                match self.screen_telemetry.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buffer[..n]).to_string();
                        
                        let n_u32 = n as u32;
                        tracelogging::write_event!(
                            CONDRIVER_PROVIDER,
                            "ConDriver_PipeRead",
                            u32("bytes_read", &n_u32),
                            str8("payload", chunk.as_str())
                        );
                        
                        // Dispatch to log_targets
                        for target in &self.log_targets {
                            match target {
                                crate::condriver::args::LogTarget::Console => {
                                    print!("{}", chunk);
                                    let _ = std::io::stdout().flush();
                                }
                                crate::condriver::args::LogTarget::File(path) => {
                                    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(path) {
                                        let _ = file.write_all(chunk.as_bytes());
                                    }
                                }
                                crate::condriver::args::LogTarget::Memory(_) => {
                                    self.memory_log.push(chunk.clone());
                                }
                            }
                        }

                        self.internal_accumulator.push_str(&chunk);

                        if re.is_match(&self.internal_accumulator) {
                            return Ok(self.internal_accumulator.clone());
                        }
                    }
                    Err(e) => return Err(e),
                }
            } else if peek_result.is_ok() {
                // No bytes available, wait a bit and check again
                thread::sleep(Duration::from_millis(10));
            } else {
                let err = peek_result.unwrap_err();
                let code = err.code().0 as u32;
                if code == 0x800700E6 || code == 0x80070215 { // ERROR_BAD_PIPE or ERROR_PIPE_LISTENING
                    thread::sleep(Duration::from_millis(10));
                } else {
                    println!("Peek error: {:?}", err);
                    // Pipe closed or error
                    break;
                }
            }
        }

        Ok(self.internal_accumulator.clone())
    }

    /// Internal helper to format the command line for OpenConsole.exe
    pub fn format_command_line(
        exe_path: &str,
        server_handle: usize,
        signal_handle: usize,
        telemetry_pipe: &str,
        target_cmd: &str,
        target_args: &[String],
    ) -> String {
        let mut full_cmd = format!(
            r#""{}" --headless --textMeasurement graphemes --width 277 --height 77 --server 0x{:x} --signal 0x{:x} --driver-pipe {} -- "{}""#,
            exe_path, server_handle, signal_handle, telemetry_pipe, target_cmd
        );
        for arg in target_args {
            full_cmd.push(' ');
            if arg.contains(' ') {
                full_cmd.push('"');
                full_cmd.push_str(arg);
                full_cmd.push('"');
            } else {
                full_cmd.push_str(arg);
            }
        }
        println!("DEBUG FULL CMD: {}", full_cmd);
        full_cmd
    }

    /// Sends raw keystroke data to the remote input pipe.
    pub fn send_keystroke(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.remote_input.write_all(data)?;
        self.remote_input.flush()?;
        Ok(())
    }

    /// Creates a pair of anonymous pipes with the inheritance flag set to true.
    pub fn create_inheritable_pipe() -> std::io::Result<(File, File)> {
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: true.into(),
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
    pub fn create_telemetry_pipe() -> std::io::Result<(File, String)> {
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

            let raw_handle = h_pipe.0 as isize;
            std::thread::spawn(move || {
                let _ = windows::Win32::System::Pipes::ConnectNamedPipe(
                    HANDLE(raw_handle as *mut _),
                    None
                );
                let raw_handle_u64 = raw_handle as u64;
                tracelogging::write_event!(
                    CONDRIVER_PROVIDER,
                    "ConDriver_PipeConnected",
                    u64("raw_handle", &raw_handle_u64)
                );
            });

            Ok((File::from_raw_handle(h_pipe.0 as *mut _), pipe_name))
        }
    }
}

impl Drop for ConDriver {
    fn drop(&mut self) {
        unsafe {
            if !self.process_handle.is_invalid() {
                let _ = CloseHandle(self.process_handle);
            }
            if !self.thread_handle.is_invalid() {
                let _ = CloseHandle(self.thread_handle);
            }
            if let Some(h) = self.hpcon {
                ClosePseudoConsole(h);
            }
        }
    }
}
