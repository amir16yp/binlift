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
