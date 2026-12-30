//! ws2_32: there is no network, and programs are told that nobody answers.

use crate::core::*;

//= i32 WSAStartup#115(i16, ptr)
#[no_mangle]
pub extern "C" fn x_WSAStartup(version: u32, to: u32) -> i32 {
    bytes(to, 400).fill(0);
    write(to, version as u16);
    write(to + 2, 0x202u16);
    0
}
//= i32 WSACleanup#116() => 0
// The network is down.
//= i32 WSAGetLastError#111() => 10050
//= i64 socket#23(i32, i32, i32) => -1
//= i32 connect#4(i64, ptr, i32) => -1
//= i32 send#19|recv#16(i64, ptr, i32, i32) => -1
//= i32 closesocket#3(i64) => -1
//= i32 htons#9(i32)
#[no_mangle]
pub extern "C" fn x_htons(v: u32) -> i32 {
    (v as u16).swap_bytes() as i32
}
//= i32 inet_addr#11(ptr)
#[no_mangle]
pub extern "C" fn x_inet_addr(text: u32) -> i32 {
    let text = String::from_utf8_lossy(cstr(text)).into_owned();
    text.parse::<std::net::Ipv4Addr>().map_or(-1, |a| i32::from_le_bytes(a.octets()))
}
//= i64 accept#1(i64, ptr, ptr) => -1
//= i32 bind#2(i64, ptr, i32) => -1
//= i32 ioctlsocket#10(i64, i32, ptr) => -1
//= i32 listen#13(i64, i32) => -1
//= i32 recvfrom#17(i64, ptr, i32, i32, ptr, ptr) => -1
//= i32 select#18(i32, ptr, ptr, ptr, ptr) => -1
//= i32 sendto#20(i64, ptr, i32, i32, ptr, i32) => -1
//= i32 setsockopt#21(i64, i32, i32, ptr, i32) => -1
//= ptr gethostbyname#52(ptr) => 0
//= i32 ntohs#15(i32) = x_htons
//= i32 WSASetBlockingHook#109(ptr) => 0
//= i32 WSAUnhookBlockingHook#110() => 0
//= i32 WSACancelBlockingCall#113() => 0

//= i32 htonl#8(i32)
//= i32 ntohl#14(i32) = x_htonl
#[no_mangle]
pub extern "C" fn x_htonl(v: u32) -> i32 {
    v.swap_bytes() as i32
}

//= ptr inet_ntoa#12(i32)
#[no_mangle]
pub extern "C" fn x_inet_ntoa(address: u32) -> u32 {
    static mut TEXT: u32 = 0;
    let to = unsafe {
        if TEXT == 0 {
            TEXT = alloc(16);
        }
        TEXT
    };
    put_str(to, 16, std::net::Ipv4Addr::from(address.to_le_bytes()).to_string().as_bytes());
    to
}