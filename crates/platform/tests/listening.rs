//! ② 进程的监听 socket（票 65）：开发服务器的就绪要核对监听属于受管实例，而不只是端口上有人监听。

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};

use durio_platform::Platform;

#[test]
fn a_process_lists_exactly_its_listening_tcp_sockets_with_their_local_addresses() {
    let platform = durio_platform::current();
    let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let v6 = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).unwrap();
    let any = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    // 已连接的两端都不是监听。
    let client = TcpStream::connect(v4.local_addr().unwrap()).unwrap();
    let (accepted, _) = v4.accept().unwrap();

    let listening = platform.listening_sockets(std::process::id()).unwrap();

    for expected in [v4.local_addr(), v6.local_addr(), any.local_addr()] {
        let expected = expected.unwrap();
        assert_eq!(
            listening.iter().filter(|a| **a == expected).count(),
            1,
            "{expected} is not listed once in {listening:?}"
        );
    }
    // 接受下来的一端与监听者同一本地地址：只列一次即说明它没有被当作监听。
    assert_eq!(accepted.local_addr().unwrap(), v4.local_addr().unwrap());
    assert!(
        !listening.contains(&client.local_addr().unwrap()),
        "{listening:?} lists the connected client"
    );
}

#[test]
fn a_process_that_has_gone_lists_nothing() {
    let mut child = std::process::Command::new("/usr/bin/true").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();

    assert_eq!(
        durio_platform::current().listening_sockets(pid).unwrap(),
        Vec::<SocketAddr>::new()
    );
}
