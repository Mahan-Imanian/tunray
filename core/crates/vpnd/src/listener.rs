// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Where the engine waits for the app: a named pipe on Windows, a socket in this user's own folder elsewhere.

#[cfg(windows)]
mod system {
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
    use vpn_svc::secure::SecurityAttributes;

    pub type Conn = NamedPipeServer;

    pub struct Listener {
        name: String,
        attrs: Option<SecurityAttributes>,
        next: NamedPipeServer,
    }

    /// Only this user and SYSTEM may open the pipe. The default would let other accounts read state, including the
    /// local proxy password. The SID is named rather than OW because an elevated engine's pipe is owned by Administrators.
    fn pipe_attrs() -> Option<SecurityAttributes> {
        let sid = vpn_ipc::win::current_user_sid()?;
        SecurityAttributes::from_sddl(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})")).ok()
    }

    fn create_pipe(name: &str, first: bool, attrs: Option<&SecurityAttributes>) -> std::io::Result<NamedPipeServer> {
        let mut o = ServerOptions::new();
        o.first_pipe_instance(first).reject_remote_clients(true);
        match attrs {
            // SAFETY: the attributes outlive the call, and CreateNamedPipeW copies the descriptor.
            Some(a) => unsafe { o.create_with_security_attributes_raw(name, a.as_ptr() as *mut _) },
            None => o.create(name),
        }
    }

    impl Listener {
        /// Fails when another engine of this user has the name.
        pub fn bind(name: &str) -> std::io::Result<Self> {
            let attrs = pipe_attrs();
            let next = create_pipe(name, true, attrs.as_ref())?;
            Ok(Self { name: name.into(), attrs, next })
        }

        /// None when a client went away before it was served.
        pub async fn accept(&mut self) -> std::io::Result<Option<Conn>> {
            if self.next.connect().await.is_err() {
                return Ok(None);
            }
            let next = create_pipe(&self.name, false, self.attrs.as_ref())?;
            Ok(Some(std::mem::replace(&mut self.next, next)))
        }
    }

    /// Whether an engine for this user already listens on the pipe.
    pub fn engine_running(name: &str) -> bool {
        match ClientOptions::new().open(name) {
            Ok(_) => true,
            // ERROR_PIPE_BUSY: it's there, with every instance taken.
            Err(e) => e.raw_os_error() == Some(231),
        }
    }

    pub async fn asked_to_end() {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[cfg(unix)]
mod system {
    use std::io::{Error, ErrorKind};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use std::path::Path;

    use tokio::net::{UnixListener, UnixStream};
    use tokio::signal::unix::{SignalKind, signal};

    pub type Conn = UnixStream;

    pub struct Listener {
        inner: UnixListener,
        uid: u32,
        /// Held for as long as the engine runs, so a second one can't take the socket.
        _lock: std::fs::File,
    }

    /// The socket's folder, readable by this user alone.
    fn prepare(dir: &Path, uid: u32) -> std::io::Result<()> {
        if !dir.exists() {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        }
        let m = std::fs::symlink_metadata(dir)?;
        if !m.is_dir() || m.uid() != uid {
            return Err(Error::new(ErrorKind::PermissionDenied, format!("{} isn't this user's own folder", dir.display())));
        }
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
    }

    impl Listener {
        /// Fails when another engine of this user has the socket.
        pub fn bind(name: &str) -> std::io::Result<Self> {
            let path = Path::new(name);
            let uid = vpn_ipc::user_id();
            prepare(path.parent().ok_or(ErrorKind::InvalidInput)?, uid)?;
            let lock = std::fs::OpenOptions::new().create(true).append(true).open(path.with_extension("lock"))?;
            // SAFETY: an open file's descriptor.
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                return Err(Error::last_os_error());
            }
            // Left by an engine that was killed. Its lock is free, so nobody listens on it.
            let _ = std::fs::remove_file(path);
            let inner = UnixListener::bind(path)?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            Ok(Self { inner, uid, _lock: lock })
        }

        /// None when the client went away or runs as another user.
        pub async fn accept(&mut self) -> std::io::Result<Option<Conn>> {
            let Ok((c, _)) = self.inner.accept().await else {
                // Out of file descriptors it fails at once every time.
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                return Ok(None);
            };
            Ok(c.peer_cred().is_ok_and(|p| p.uid() == self.uid).then_some(c))
        }
    }

    /// Whether an engine for this user already listens on the socket.
    pub fn engine_running(name: &str) -> bool {
        std::os::unix::net::UnixStream::connect(name).is_ok()
    }

    /// Ctrl+C, the end of the session, or the system shutting down.
    pub async fn asked_to_end() {
        let (Ok(mut term), Ok(mut hup)) = (signal(SignalKind::terminate()), signal(SignalKind::hangup())) else {
            let _ = tokio::signal::ctrl_c().await;
            return;
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
            _ = hup.recv() => {}
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[tokio::test]
        async fn one_engine_per_user_and_a_stale_socket_is_replaced() {
            let dir = std::env::temp_dir().join(format!("tunray-listen-{}", std::process::id()));
            let name = dir.join("engine.sock").to_string_lossy().into_owned();
            assert!(!engine_running(&name));
            let mut l = Listener::bind(&name).unwrap();
            assert!(Listener::bind(&name).is_err());
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
            let (got, client) = tokio::join!(l.accept(), UnixStream::connect(&name));
            assert!(got.unwrap().is_some() && client.is_ok());
            drop(l);
            assert!(Path::new(&name).exists());
            assert!(Listener::bind(&name).is_ok());
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

pub use system::{Conn, Listener, asked_to_end, engine_running};
