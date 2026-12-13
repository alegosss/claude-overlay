//! HTTPS GET with Windows' own WinHTTP (redirects, proxy and TLS included)
//! and SHA-256 with BCrypt, so the update check needs no extra crate.

use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn last_error(what: &str) -> String {
    format!("{what} failed ({})", unsafe { windows_sys::Win32::Foundation::GetLastError() })
}

/// Downloads `url`. `progress(read, total)` is called as data comes in
/// (total is 0 when the server doesn't say); returning false cancels.
pub fn get(url: &str, accept: &str, mut progress: impl FnMut(u64, u64) -> bool) -> Result<Vec<u8>, String> {
    let wurl = crate::win::wide(url);
    let mut uc = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        dwHostNameLength: u32::MAX,
        dwUrlPathLength: u32::MAX,
        dwExtraInfoLength: u32::MAX,
        ..Default::default()
    };
    unsafe {
        if WinHttpCrackUrl(wurl.as_ptr(), 0, 0, &mut uc) == 0 {
            return Err(last_error("Reading the address"));
        }
        let host: Vec<u16> = std::slice::from_raw_parts(uc.lpszHostName, uc.dwHostNameLength as usize).iter().copied().chain([0]).collect();
        // Path and query together (the query starts right after the path).
        let path_len = (uc.dwUrlPathLength + uc.dwExtraInfoLength) as usize;
        let path: Vec<u16> = std::slice::from_raw_parts(uc.lpszUrlPath, path_len).iter().copied().chain([0]).collect();
        let secure = uc.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;

        let agent = crate::win::wide(concat!("claude-overlay/", env!("CARGO_PKG_VERSION")));
        let session = Handle(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
        if session.0.is_null() {
            return Err(last_error("Opening the connection"));
        }
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let conn = Handle(WinHttpConnect(session.0, host.as_ptr(), uc.nPort, 0));
        if conn.0.is_null() {
            return Err(last_error("Connecting"));
        }
        let verb = crate::win::wide("GET");
        let req = Handle(WinHttpOpenRequest(conn.0, verb.as_ptr(), path.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { 0 }));
        if req.0.is_null() {
            return Err(last_error("Opening the request"));
        }
        let headers = crate::win::wide(&format!("Accept: {accept}\r\n"));
        WinHttpAddRequestHeaders(req.0, headers.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD);
        if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
            return Err(last_error("Connecting"));
        }
        let number = |info: u32| -> u64 {
            let mut v: u32 = 0;
            let mut len = 4u32;
            if WinHttpQueryHeaders(req.0, info | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut v as *mut u32 as *mut _, &mut len, std::ptr::null_mut()) == 0 {
                return 0;
            }
            v as u64
        };
        let status = number(WINHTTP_QUERY_STATUS_CODE);
        if status != 200 {
            return Err(format!("The server answered {status}"));
        }
        let total = number(WINHTTP_QUERY_CONTENT_LENGTH);
        let mut out = Vec::with_capacity(total as usize);
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut n = 0u32;
            if WinHttpReadData(req.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut n) == 0 {
                return Err(last_error("Downloading"));
            }
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
            if !progress(out.len() as u64, total) {
                return Err("Cancelled".into());
            }
        }
        Ok(out)
    }
}

/// SHA-256 of `data`, as lower-case hex.
pub fn sha256(data: &[u8]) -> String {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    out.iter().map(|b| format!("{b:02x}")).collect()
}
