//! ② 伪终端接缝（票 64）：新开的伪终端有给定尺寸，调整尺寸后从设备一侧读到新尺寸；两端都是 close-on-exec。

use std::os::fd::AsRawFd;

use durio_platform::Platform;

fn size_of(fd: &impl AsRawFd) -> (u16, u16) {
    let size = winsize_of(fd);
    (size.ws_row, size.ws_col)
}

fn winsize_of(fd: &impl AsRawFd) -> libc::winsize {
    let mut size = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: 描述符有效，`size` 是有效的出参。
    assert_eq!(
        unsafe { libc::ioctl(fd.as_raw_fd(), libc::TIOCGWINSZ, &mut size) },
        0
    );
    size
}

fn close_on_exec(fd: &impl AsRawFd) -> bool {
    // SAFETY: 描述符有效。
    let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) };
    flags & libc::FD_CLOEXEC != 0
}

#[test]
fn a_new_terminal_has_the_given_size_follows_a_resize_and_is_not_inherited() {
    let platform = durio_platform::current();
    let terminal = platform.open_terminal(24, 80).unwrap();

    assert!(
        terminal.path.to_str().unwrap().starts_with("/dev/ttys"),
        "{}",
        terminal.path.display()
    );
    assert_eq!(size_of(&terminal.device), (24, 80));
    platform
        .resize_terminal(std::os::fd::AsFd::as_fd(&terminal.controller), 30, 100)
        .unwrap();
    assert_eq!(size_of(&terminal.device), (30, 100));
    let pixels = winsize_of(&terminal.device);
    assert_eq!(
        (pixels.ws_xpixel, pixels.ws_ypixel),
        (0, 0),
        "no pixel size is claimed"
    );
    assert!(close_on_exec(&terminal.controller) && close_on_exec(&terminal.device));
}

#[test]
fn resizing_something_that_is_not_a_terminal_fails() {
    let (reader, _writer) = std::io::pipe().unwrap();
    let fd = std::os::fd::OwnedFd::from(reader);
    let refused = durio_platform::current().resize_terminal(std::os::fd::AsFd::as_fd(&fd), 1, 1);
    assert!(refused.is_err());
}
