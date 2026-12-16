//! Reverse DNS for Windows (`platform::host_name_of`): `std` looks names up
//! but not addresses, and the radio directory asks its clients to do both.
#![allow(unsafe_code)] // GetNameInfoW only; the block has a SAFETY comment.

use std::net::{IpAddr, ToSocketAddrs};

use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, GetNameInfoW, NI_NAMEREQD, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
};

/// The longest name Windows gives (`NI_MAXHOST`).
const MAX_HOST: usize = 1025;

pub fn host_name_of(ip: IpAddr) -> Option<String> {
    // `std` starts Winsock (WSAStartup) with its first lookup.
    let _ = ("127.0.0.1", 0).to_socket_addrs();
    let mut name = [0u16; MAX_HOST];
    // SAFETY: both address structs are plain data (all zero is valid) and
    // live through the call, which gets their exact size; the name buffer's
    // length is passed, and no service name is asked for.
    let rc = unsafe {
        let (mut v4, mut v6): (SOCKADDR_IN, SOCKADDR_IN6) = (std::mem::zeroed(), std::mem::zeroed());
        let (address, size): (*const SOCKADDR, usize) = match ip {
            IpAddr::V4(ip) => {
                v4.sin_family = AF_INET;
                v4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
                ((&raw const v4).cast(), size_of::<SOCKADDR_IN>())
            }
            IpAddr::V6(ip) => {
                v6.sin6_family = AF_INET6;
                v6.sin6_addr.u.Byte = ip.octets();
                ((&raw const v6).cast(), size_of::<SOCKADDR_IN6>())
            }
        };
        GetNameInfoW(
            address,
            size as i32,
            name.as_mut_ptr(),
            MAX_HOST as u32,
            std::ptr::null_mut(),
            0,
            NI_NAMEREQD as i32,
        )
    };
    if rc != 0 {
        return None;
    }
    let len = name.iter().position(|&c| c == 0)?;
    String::from_utf16(&name[..len]).ok().filter(|n| !n.is_empty())
}
