// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

#[cfg(windows)]
use std::os::windows::io::RawHandle;
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
use anyhow::Context;
use anyhow::{Result, bail};
use serde_json::Value;
use tokio::io::{AsyncWriteExt, BufReader, ReadHalf, WriteHalf};
#[cfg(unix)]
use tokio::net::UnixStream as Stream;
#[cfg(windows)]
use tokio::net::windows::named_pipe::NamedPipeClient as Stream;
#[cfg(windows)]
use windows_sys::Win32::Foundation::{ERROR_PIPE_BUSY, GetLastError, INVALID_HANDLE_VALUE};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_READ_ATTRIBUTES, FILE_READ_DATA, FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, OPEN_EXISTING, READ_CONTROL, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    SYNCHRONIZE,
};

use crate::proto::{ClientMessage, Event, MAX_LINE, Request, ServerMessage, read_line_capped};

pub struct Client {
    reader: BufReader<ReadHalf<Stream>>,
    writer: WriteHalf<Stream>,
    next_id: u64,
    buf: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub ok: bool,
    pub data: Value,
}

#[cfg(unix)]
async fn open(require_admin_owner: bool) -> Result<Stream> {
    let stream = match Stream::connect(crate::PIPE_NAME).await {
        Ok(s) => s,
        Err(e) => bail!("The VPN-mode service isn't running ({e})"),
    };
    // systemd and launchd open the socket as root before the service runs.
    if require_admin_owner && stream.peer_cred()?.uid() != 0 {
        bail!("The VPN-mode socket isn't root's, so it was not trusted");
    }
    Ok(stream)
}

/// Asks only for the rights the pipe grants users; GENERIC_WRITE would add FILE_CREATE_PIPE_INSTANCE and be refused.
/// Returned as an integer so no raw pointer is held across an await (keeps the future Send).
#[cfg(windows)]
fn open_raw(name: &str) -> std::io::Result<usize> {
    let w = crate::secure::wide(name);
    let access = FILE_READ_DATA | FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES | READ_CONTROL | SYNCHRONIZE;
    let h = unsafe { CreateFileW(w.as_ptr(), access, 0, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, std::ptr::null_mut()) };
    if h == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::from_raw_os_error(unsafe { GetLastError() } as i32));
    }
    Ok(h as usize)
}

/// With `require_admin_owner` the pipe must belong to SYSTEM or Administrators, so a pipe another user squats never gets credentials.
#[cfg(windows)]
async fn open(require_admin_owner: bool) -> Result<Stream> {
    let mut tries = 0;
    let raw = loop {
        match open_raw(crate::PIPE_NAME) {
            Ok(h) => break h,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && tries < 20 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) if e.raw_os_error() == Some(2) => bail!("The VPN-mode service isn't running ({e})"),
            Err(e) => return Err(e).context("connecting to the VPN-mode service"),
        }
    };
    let raw = raw as RawHandle;
    if require_admin_owner && !crate::secure::handle_owned_by_admin(raw as _).unwrap_or(false) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(raw as _) };
        bail!("The VPN-mode pipe isn't owned by SYSTEM or Administrators, so it was not trusted");
    }
    Ok(unsafe { Stream::from_raw_handle(raw) }?)
}

impl Client {
    pub async fn connect(require_admin_owner: bool) -> Result<Self> {
        let (r, w) = tokio::io::split(open(require_admin_owner).await?);
        Ok(Self { reader: BufReader::new(r), writer: w, next_id: 1, buf: Vec::new() })
    }

    pub async fn send(&mut self, req: Request) -> Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        let mut line = serde_json::to_vec(&ClientMessage { id, req })?;
        line.push(b'\n');
        self.writer.write_all(&line).await?;
        Ok(id)
    }

    pub async fn next(&mut self) -> Result<ServerMessage> {
        if !read_line_capped(&mut self.reader, &mut self.buf, MAX_LINE * 4).await? {
            bail!("The VPN-mode service closed the connection");
        }
        let msg = serde_json::from_slice(&self.buf);
        self.buf.clear();
        Ok(msg?)
    }

    /// Events that arrive while waiting go to `on_event`.
    pub async fn request(&mut self, req: Request, mut on_event: impl FnMut(Event)) -> Result<Reply> {
        let id = self.send(req).await?;
        loop {
            match self.next().await? {
                ServerMessage::Reply { id: rid, ok, data } if rid == id => return Ok(Reply { ok, data }),
                ServerMessage::Reply { .. } => {}
                ServerMessage::Push { event } => on_event(event),
            }
        }
    }
}
