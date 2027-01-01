pub enum Error {
    Request(u32),
    Limit,
}
use Error::*;
type Result<T> = std::result::Result<T, Error>;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::{Win32::Networking::WinHttp::*, core::w};

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            Err(Request(0))
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // The owned synchronous handle is closed exactly once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

pub(crate) struct Client {
    connection: Handle,
    _session: Handle,
    started: Instant,
}

fn ok(result: i32) -> Result<()> {
    if result != 0 { Ok(()) } else { Err(Request(0)) }
}

impl Client {
    pub(crate) fn new(host: &str) -> Result<Self> {
        Self::connect(host, WINHTTP_ACCESS_TYPE_NO_PROXY)
    }

    pub(crate) fn for_news(host: &str) -> Result<Self> {
        Self::connect(host, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY)
    }

    fn connect(host: &str, access: u32) -> Result<Self> {
        let host: Vec<u16> = host.encode_utf16().chain([0]).collect();
        let started = Instant::now();
        // Both modes use OS certificate validation. Requests disable auth, cookies and redirects.
        unsafe {
            let session = Handle::new(WinHttpOpen(w!("AgentDeck"), access, null(), null(), 0))?;
            let protocol = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
            ok(WinHttpSetOption(
                session.0,
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                (&raw const protocol).cast(),
                4,
            ))?;
            ok(WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000))?;
            let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
            Ok(Self {
                connection,
                _session: session,
                started,
            })
        }
    }

    pub(crate) fn get(&self, path: &str, headers: &str, limit: usize) -> Result<Vec<u8>> {
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let headers: Vec<u16> = headers.encode_utf16().chain([0]).collect();
        self.check_deadline()?;
        // All strings are NUL-terminated. Options and buffers are live through each synchronous call.
        unsafe {
            let request = Handle::new(WinHttpOpenRequest(
                self.connection.0,
                w!("GET"),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let disabled = WINHTTP_DISABLE_REDIRECTS
                | WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_COOKIES;
            ok(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&raw const disabled).cast(),
                4,
            ))?;
            ok(WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                u32::MAX,
                null(),
                0,
                0,
                0,
            ))?;
            ok(WinHttpReceiveResponse(request.0, null_mut()))?;
            let mut status = 0u32;
            let mut status_size = 4;
            ok(WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut status_size,
                null_mut(),
            ))?;
            if status != 200 {
                return Err(Request(status));
            }
            let mut body = Vec::new();
            let mut buffer = [0u8; 8192];
            loop {
                self.check_deadline()?;
                let mut read = 0;
                ok(WinHttpReadData(
                    request.0,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut read,
                ))?;
                if read == 0 {
                    return Ok(body);
                }
                if body.len() + read as usize > limit {
                    return Err(Limit);
                }
                body.extend_from_slice(&buffer[..read as usize]);
            }
        }
    }

    fn check_deadline(&self) -> Result<()> {
        if self.started.elapsed() >= Duration::from_secs(45) {
            return Err(Request(0));
        }
        Ok(())
    }
}
