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

#[test]
fn a_process_with_many_descriptors_lists_every_listener() {
    let listeners: Vec<TcpListener> = (0..80)
        .map(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap())
        .collect();

    let listening = durio_platform::current()
        .listening_sockets(std::process::id())
        .unwrap();

    for listener in &listeners {
        let address = listener.local_addr().unwrap();
        assert!(listening.contains(&address), "{address} missing");
    }
}

#[test]
fn a_process_that_has_exited_but_is_not_reaped_lists_nothing() {
    let platform = durio_platform::current();
    let mut child = std::process::Command::new("/usr/bin/true").spawn().unwrap();
    let pid = child.id();
    platform.wait_child_exited(pid).unwrap();

    let listed = platform.listening_sockets(pid);
    child.wait().unwrap();

    assert_eq!(listed.unwrap(), Vec::<SocketAddr>::new());
}

#[test]
fn a_process_that_may_not_be_inspected_is_an_error_not_an_empty_list() {
    // launchd（pid 1）属于 root：查看它的描述符被拒绝，不能当作没有监听。
    let listed = durio_platform::current().listening_sockets(1);

    assert!(listed.is_err(), "{listed:?}");
}

#[test]
fn a_running_process_without_any_descriptor_lists_nothing() {
    // 关闭了全部描述符的进程：proc_pidinfo 返回 0 且不置 errno（僵尸与已回收的进程置 ESRCH）。
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "exec 0<&- 1>&- 2>&- /bin/sleep 5"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let descriptors = || {
        let mut buffer = [0u8; 1024];
        // SAFETY: 缓冲区有 1024 字节；只读取该进程的描述符列表。
        unsafe {
            libc::proc_pidinfo(
                pid as libc::c_int,
                libc::PROC_PIDLISTFDS,
                0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as libc::c_int,
            )
        }
    };
    for _ in 0..250 {
        if descriptors() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(descriptors(), 0, "the shell never closed its descriptors");

    let listed = durio_platform::current().listening_sockets(pid);
    let _ = child.kill();
    child.wait().unwrap();

    assert_eq!(listed.unwrap(), Vec::<SocketAddr>::new());
}
