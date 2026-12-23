use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

pub fn bind_loopback(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))
}

pub fn connect_loopback(
    address: SocketAddr,
    timeout: Duration,
) -> io::Result<TcpStream> {
    if !address.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "offline network API only connects to loopback addresses",
        ));
    }
    if timeout.is_zero() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "connect timeout must be non-zero",
        ));
    }
    TcpStream::connect_timeout(&address, timeout)
}

pub fn set_io_timeouts(stream: &TcpStream, timeout: Duration) -> io::Result<()> {
    if timeout.is_zero() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "I/O timeout must be non-zero",
        ));
    }
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))
}

#[cfg(test)]
mod tests {
    use super::{bind_loopback, connect_loopback, set_io_timeouts};
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::thread;
    use std::time::Duration;

    #[test]
    fn loopback_socket_uses_explicit_timeouts() {
        let listener = bind_loopback(0).expect("bind loopback");
        let address = listener.local_addr().expect("listener address");
        let accept = thread::spawn(move || listener.accept().expect("accept"));
        let stream = connect_loopback(address, Duration::from_secs(2)).expect("connect");
        set_io_timeouts(&stream, Duration::from_secs(1)).expect("set timeouts");
        let _accepted = accept.join().expect("accept task");
    }

    #[test]
    fn non_loopback_and_zero_timeout_are_rejected() {
        let remote = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)), 80);
        assert_eq!(
            connect_loopback(remote, Duration::from_secs(1))
                .expect_err("non-loopback must not connect")
                .kind(),
            std::io::ErrorKind::PermissionDenied
        );
        let local = SocketAddr::from(([127, 0, 0, 1], 1));
        assert_eq!(
            connect_loopback(local, Duration::ZERO)
                .expect_err("zero timeout must be rejected")
                .kind(),
            std::io::ErrorKind::InvalidInput
        );
    }
}