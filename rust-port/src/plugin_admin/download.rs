use std::ffi::c_void;
use std::io::{self, Read};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::core::w;

use super::{invalid, wide};

const TIMEOUT_MS: i32 = 10_000;

struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }

    fn option(&self, option: u32, value: u32) -> io::Result<()> {
        checked(unsafe {
            WinHttpSetOption(
                self.0,
                option,
                (&raw const value).cast(),
                size_of::<u32>() as u32,
            )
        })
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

pub(super) fn check_cancel(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(io::Error::other("Plugin operation canceled"))
    } else {
        Ok(())
    }
}

pub(super) struct Response<'a> {
    request: Handle,
    _connection: Handle,
    _session: Handle,
    cancel: &'a AtomicBool,
    started: Instant,
}

impl<'a> Response<'a> {
    pub(super) fn get(
        url: &str,
        allow_redirects: bool,
        cancel: &'a AtomicBool,
    ) -> io::Result<Self> {
        Self::get_with_agent(url, allow_redirects, cancel, w!("notex Plugin Admin"))
    }

    fn get_with_agent(
        url: &str,
        allow_redirects: bool,
        cancel: &'a AtomicBool,
        agent: *const u16,
    ) -> io::Result<Self> {
        check_cancel(cancel)?;
        let started = Instant::now();
        let (host, path, port) = parts(url)?;
        let session = Handle::new(unsafe {
            WinHttpOpen(
                agent,
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            )
        })?;
        checked(unsafe {
            WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS)
        })?;
        session.option(
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2,
        )?;
        let connection = Handle::new(unsafe { WinHttpConnect(session.0, host.as_ptr(), port, 0) })?;
        let request = Handle::new(unsafe {
            WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            )
        })?;
        request.option(
            WINHTTP_OPTION_AUTOLOGON_POLICY,
            WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
        )?;
        request.option(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
        )?;
        request.option(
            WINHTTP_OPTION_REDIRECT_POLICY,
            if allow_redirects {
                WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP
            } else {
                WINHTTP_OPTION_REDIRECT_POLICY_NEVER
            },
        )?;
        request.option(WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS, 5)?;
        request.option(WINHTTP_OPTION_REJECT_USERPWD_IN_URL, 1)?;
        checked(unsafe { WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) })?;
        check_cancel(cancel)?;
        checked(unsafe { WinHttpReceiveResponse(request.0, null_mut()) })?;
        let mut status = 0u32;
        let mut length = size_of::<u32>() as u32;
        checked(unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut length,
                null_mut(),
            )
        })?;
        if status != 200 {
            return Err(io::Error::other(format!(
                "Download server returned HTTP {status}"
            )));
        }
        Ok(Self {
            request,
            _connection: connection,
            _session: session,
            cancel,
            started,
        })
    }
}

pub(crate) fn preview_image<'a>(url: &str, cancel: &'a AtomicBool) -> io::Result<impl Read + 'a> {
    Response::get_with_agent(url, true, cancel, w!("notex Markdown Preview"))
}

/// A release feed or setup download of the updater. Redirects stay on HTTPS.
pub(crate) fn update_request<'a>(url: &str, cancel: &'a AtomicBool) -> io::Result<impl Read + 'a> {
    Response::get_with_agent(url, true, cancel, w!("NoteX Updater"))
}

impl Read for Response<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        check_cancel(self.cancel)?;
        if self.started.elapsed() > Duration::from_secs(180) {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Plugin download exceeded three minutes",
            ));
        }
        let mut length = 0;
        checked(unsafe {
            WinHttpReadData(
                self.request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len().min(64 * 1024) as u32,
                &mut length,
            )
        })?;
        Ok(length as usize)
    }
}

fn parts(url: &str) -> io::Result<(Vec<u16>, Vec<u16>, u16)> {
    if url.len() > 4096
        || !url.starts_with("https://")
        || url.contains(['#', '\\'])
        || url.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(invalid(
            "Plugin downloads require an HTTPS URL without credentials or fragments",
        ));
    }
    let url = wide(url);
    let mut parts = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        dwHostNameLength: u32::MAX,
        dwUrlPathLength: u32::MAX,
        ..Default::default()
    };
    checked(unsafe { WinHttpCrackUrl(url.as_ptr(), 0, ICU_REJECT_USERPWD, &mut parts) })?;
    if parts.dwHostNameLength == 0 || parts.dwUrlPathLength == 0 || parts.nPort == 0 {
        return Err(invalid("Plugin download URL has no host or path"));
    }
    // WinHTTP returns spans into the input URL because the component lengths were nonzero.
    let component = |pointer: *const u16, length| {
        unsafe { std::slice::from_raw_parts(pointer, length as usize) }
            .iter()
            .copied()
            .chain([0])
            .collect()
    };
    Ok((
        component(parts.lpszHostName, parts.dwHostNameLength),
        component(parts.lpszUrlPath, parts.dwUrlPathLength),
        parts.nPort,
    ))
}

fn checked(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
