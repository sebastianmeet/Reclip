use crate::draw::wide;
use std::{io, ptr::null_mut};
use windows_sys::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn command() -> io::Result<Vec<u16>> {
    let exe = std::env::current_exe()?;
    let cmd = wide(&format!("\"{}\" --startup", exe.display()));
    if cmd.len() > 260 {
        return Err(io::Error::from_raw_os_error(206));
    }
    Ok(cmd)
}

pub fn enabled() -> bool {
    let Ok(cmd) = command() else { return false };
    let mut buf = [0u16; 260];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide("Reclip").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    result == 0 && buf[..bytes as usize / 2] == cmd[..]
}

pub fn set(on: bool) -> io::Result<()> {
    let key = wide(RUN);
    let name = wide("Reclip");
    let status = unsafe {
        if on {
            let cmd = command()?;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        } else {
            if !enabled() {
                return Ok(());
            }
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        }
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}
