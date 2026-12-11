//! FlipCTL application lifecycle on the local compositor's control socket.
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

pub fn background() {
    let Some(path) = std::env::var_os("FLIPCTL_SOCKET") else {
        return;
    };
    std::thread::spawn(move || {
        let result = (|| -> std::io::Result<()> {
            let mut socket = UnixStream::connect(path)?;
            let timeout = Some(Duration::from_millis(500));
            socket.set_write_timeout(timeout)?;
            socket.set_read_timeout(timeout)?;
            socket
                .write_all(b"POST /leave HTTP/1.1\r\nHost: flipctl\r\nContent-Length: 0\r\n\r\n")?;
            let mut status = String::new();
            BufReader::new(socket).read_line(&mut status)?;
            if status.split_ascii_whitespace().nth(1) != Some("200") {
                return Err(std::io::Error::other(format!(
                    "flipctl refused request: {}",
                    status.trim()
                )));
            }
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("Holding Pattern: could not background the window: {error}");
        }
    });
}
