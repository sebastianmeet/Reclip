//! Synchronous WinHTTP, used exclusively on the upload worker.
use super::{Result, NETWORK};
use crate::draw::wide;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn wrap(h: *mut c_void) -> Result<Self> {
        if h.is_null() {
            Err(NETWORK)
        } else {
            Ok(Self(h))
        }
    }
    unsafe fn header(&self, key: u32) -> Option<String> {
        let mut data = [0u16; 8192];
        let mut bytes = (data.len() * 2) as u32;
        if WinHttpQueryHeaders(
            self.0,
            key,
            null(),
            data.as_mut_ptr().cast(),
            &mut bytes,
            null_mut(),
        ) == 0
        {
            return None;
        }
        String::from_utf16(&data[..bytes as usize / 2]).ok()
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
pub struct Response {
    pub code: u32,
    pub location: Option<String>,
    pub range: Option<String>,
    pub data: Vec<u8>,
}
pub struct Client(Handle);
impl Client {
    pub fn new() -> Result<Self> {
        unsafe {
            let h = Handle::wrap(WinHttpOpen(
                wide("Reclip Studio/3").as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ))?;
            if WinHttpSetTimeouts(h.0, 15000, 15000, 90000, 90000) == 0 {
                return Err(NETWORK);
            }
            Ok(Self(h))
        }
    }
    pub fn send(
        &self,
        host: &str,
        method: &str,
        path: &str,
        headers: &str,
        data: &[u8],
    ) -> Result<Response> {
        unsafe {
            let c = Handle::wrap(WinHttpConnect(self.0 .0, wide(host).as_ptr(), 443, 0))?;
            let h = Handle::wrap(WinHttpOpenRequest(
                c.0,
                wide(method).as_ptr(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let flags = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
            if WinHttpSetOption(
                h.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&flags as *const u32).cast(),
                4,
            ) == 0
            {
                return Err(NETWORK);
            }
            let len = data.len() as u32;
            let body = if data.is_empty() {
                null()
            } else {
                data.as_ptr().cast()
            };
            if WinHttpSendRequest(h.0, wide(headers).as_ptr(), u32::MAX, body, len, len, 0) == 0
                || WinHttpReceiveResponse(h.0, null_mut()) == 0
            {
                return Err(NETWORK);
            }
            let mut code = 0u32;
            if WinHttpQueryHeaders(
                h.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut code as *mut u32).cast(),
                &mut 4,
                null_mut(),
            ) == 0
            {
                return Err(NETWORK);
            }
            let mut data = Vec::new();
            let mut buf = [0u8; 8192];
            loop {
                let mut n = 0;
                if WinHttpReadData(h.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                    return Err(NETWORK);
                }
                if n == 0 {
                    break;
                }
                if data.len() + n as usize > 256 * 1024 {
                    return Err(NETWORK);
                }
                data.extend_from_slice(&buf[..n as usize]);
            }
            Ok(Response {
                code,
                location: h.header(WINHTTP_QUERY_LOCATION),
                range: h.header(WINHTTP_QUERY_RANGE),
                data,
            })
        }
    }
}
