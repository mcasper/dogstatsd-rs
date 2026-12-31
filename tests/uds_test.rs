//! End-to-end tests that send metrics to a local Unix domain socket.
#![cfg(unix)]

use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::time::Duration;

use dogstatsd::{BatchingOptions, Client, OptionsBuilder};

struct TestSocket {
    socket: UnixDatagram,
    path: PathBuf,
}

impl TestSocket {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{name}-{}.sock", std::process::id()));
        let socket = UnixDatagram::bind(&path).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        TestSocket { socket, path }
    }

    fn path(&self) -> String {
        self.path.to_str().unwrap().into()
    }

    fn receive(&self) -> String {
        let mut buffer = [0; 1024];
        let size = self.socket.recv(&mut buffer).unwrap();
        String::from_utf8(buffer[..size].to_vec()).unwrap()
    }
}

impl Drop for TestSocket {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[test]
fn sends_metrics_over_uds() {
    let server = TestSocket::new("dsd-plain");
    let options = OptionsBuilder::new()
        .socket_path(Some(server.path()))
        .build();
    let client = Client::new(options).unwrap();

    client.incr("my_count", ["tag:value"]).unwrap();

    assert_eq!(server.receive(), "my_count:1|c|#tag:value");
}

#[test]
fn flushes_batched_metrics_over_uds_when_dropped() {
    let server = TestSocket::new("dsd-batch");
    let options = OptionsBuilder::new()
        .socket_path(Some(server.path()))
        .batching_options(BatchingOptions {
            max_buffer_size: 1024,
            max_time: Duration::from_secs(30),
            max_retry_attempts: 0,
            initial_retry_delay: 25,
        })
        .build();
    let client = Client::new(options).unwrap();

    client.incr("first", ["tag:value"]).unwrap();
    client.decr("second", ["tag:value"]).unwrap();
    drop(client);

    assert_eq!(
        server.receive(),
        "first:1|c|#tag:value\nsecond:-1|c|#tag:value\n"
    );
}
