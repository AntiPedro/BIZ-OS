//! A single QEMU RTL8139 in the isolated CI build. The release has no NIC.
use crate::{
    memory::Frames,
    serial,
    system::{input, out, read32},
    timer,
};
use alloc::vec;
use core::{
    arch::asm,
    sync::atomic::{fence, Ordering},
};
use smoltcp::{
    iface::{Config, Interface, SocketSet},
    phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken},
    socket::{dns, tcp},
    time::Instant,
    wire::{DnsQueryType, EthernetAddress, IpAddress, IpCidr, Ipv4Address},
};

fn put(port: u16, v: u32) {
    // PCI selector or a validated 32-bit RTL register.
    unsafe { asm!("out dx,eax",in("dx")port,in("eax")v) }
}
fn short(port: u16, v: u16) {
    // PCI command, interrupt mask/status, or RX pointer.
    unsafe { asm!("out dx,ax",in("dx")port,in("ax")v) }
}
fn pci(reg: u32) -> u32 {
    put(0xcf8, 0x80003800 | reg);
    read32(0xcfc)
}
struct Nic {
    io: u16,
    rx: *mut u8,
    tx: *mut u8,
    pos: usize,
    slot: u16,
}
impl Nic {
    fn open(frames: &mut Frames) -> Option<Self> {
        if pci(0) != 0x813910ec {
            return None;
        }
        let bar = pci(16);
        if bar & 1 == 0 || !(0x1001..0xff00).contains(&bar) {
            return None;
        }
        let io = (bar & !3) as u16;
        let command = pci(4) as u16;
        short(0xcfc, command | 5);
        out(io + 0x52, 0);
        out(io + 0x37, 16);
        let start = timer::ticks();
        while input(io + 0x37) & 16 != 0 {
            if timer::ticks() - start > 50 {
                return None;
            }
        }
        // Pin 12 KiB for the RX ring and two pages for four TX buffers.
        let mut held = vec![];
        let mut count = 0;
        let mut base = 0;
        while count < 5 && held.len() < 256 {
            let Some(frame) = frames.take() else { break };
            if frame.address() != base + count * 4096 || count == 0 {
                base = frame.address();
                count = 0;
            }
            count += 1;
            held.push(frame);
        }
        let pinned = if count == 5 && base <= (1u64 << 32) - 20480 {
            5
        } else {
            0
        };
        let unused = held.len() - pinned;
        for frame in held.into_iter().take(unused) {
            frames.release(frame)
        }
        if pinned == 0 {
            return None;
        }
        short(io + 0x3c, 0);
        put(io + 0x30, base as u32);
        for slot in 0..4u16 {
            put(
                io + 0x20 + slot * 4,
                base as u32 + 12288 + u32::from(slot) * 2048,
            );
        }
        out(io + 0x37, 12);
        put(io + 0x44, 0x0000_e78a);
        Some(Self {
            io,
            rx: (frames.offset + base) as *mut u8,
            tx: (frames.offset + base + 12288) as *mut u8,
            pos: 0,
            slot: 0,
        })
    }
    fn ready(&self) -> bool {
        read32(self.io + 16 + self.slot * 4) & (1 << 13) != 0
    }
}
struct Rx(alloc::vec::Vec<u8>);
struct Tx<'a>(&'a mut Nic);
impl RxToken for Rx {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(mut self, f: F) -> R {
        f(&mut self.0)
    }
}
impl TxToken for Tx<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut data = vec![0; len.max(60)];
        let result = f(&mut data[..len]);
        if data.len() <= 1514 {
            // The selected TX descriptor was returned to us before producing this token.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    data.as_ptr(),
                    self.0.tx.add(usize::from(self.0.slot) * 2048),
                    data.len(),
                )
            }
            fence(Ordering::SeqCst);
            put(self.0.io + 16 + self.0.slot * 4, data.len() as u32);
            self.0.slot = (self.0.slot + 1) % 4;
        }
        result
    }
}
impl Device for Nic {
    type RxToken<'a> = Rx;
    type TxToken<'a> = Tx<'a>;
    fn capabilities(&self) -> DeviceCapabilities {
        let mut cap = DeviceCapabilities::default();
        cap.medium = Medium::Ethernet;
        cap.max_transmission_unit = 1514;
        cap.max_burst_size = Some(1);
        cap
    }
    fn transmit(&mut self, _: Instant) -> Option<Tx<'_>> {
        self.ready().then_some(Tx(self))
    }
    fn receive(&mut self, _: Instant) -> Option<(Rx, Tx<'_>)> {
        if !self.ready() || input(self.io + 0x37) & 1 != 0 {
            return None;
        }
        fence(Ordering::SeqCst);
        // Hardware publishes an aligned header. The bounded frame and four
        // header bytes fit even at the last aligned ring offset.
        let p = self.rx.wrapping_add(self.pos);
        let header = unsafe { p.cast::<u32>().read_volatile() };
        let size = (header >> 16) as usize;
        if !(18..=1518).contains(&size) {
            return None;
        }
        let mut data = vec![0; size - 4];
        for (i, b) in data.iter_mut().enumerate() {
            // Do not hand a DMA-backed slice to the IP stack.
            *b = unsafe { p.add(4 + i).read_volatile() };
        }
        self.pos = (self.pos + 4 + size).next_multiple_of(4) % 8192;
        fence(Ordering::SeqCst);
        short(self.io + 0x38, (self.pos as u16).wrapping_sub(16));
        short(self.io + 0x3e, 5);
        (header & 1 != 0).then_some((Rx(data), Tx(self)))
    }
}
fn now() -> Instant {
    Instant::from_millis(timer::ticks() as i64 * 10)
}
pub fn probe(frames: &mut Frames, page: &mut Option<alloc::string::String>) {
    for invalid in [
        b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 4\r\n\r\nabc".as_slice(),
        b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 3\r\nContent-Length: 3\r\n\r\nabc",
        b"HTTP/1.0 404 Not Found\r\nContent-Type: text/html\r\nContent-Length: 3\r\n\r\nabc",
        b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nTransfer-Encoding: chunked\r\nContent-Length: 3\r\n\r\nabc"
    ] {assert!(response(invalid).is_none());}
    serial::send("HTTP INVALID REJECTED\n");
    let Some(mut nic) = Nic::open(frames) else {
        serial::send("NIC unavailable\n");
        return;
    };
    let mac = EthernetAddress(core::array::from_fn(|i| input(nic.io + i as u16)));
    let mut iface = Interface::new(Config::new(mac.into()), &mut nic, now());
    iface.update_ip_addrs(|ips| {
        let _ = ips.push(IpCidr::new(IpAddress::v4(10, 0, 2, 15), 24));
    });
    if iface
        .routes_mut()
        .add_default_ipv4_route(Ipv4Address::new(10, 0, 2, 2))
        .is_err()
    {
        return;
    }
    let mut sockets = SocketSet::new(vec![]);
    let mut resolver = dns::Socket::new(&[IpAddress::v4(10, 0, 2, 3)], vec![]);
    let Ok(query) = resolver.start_query(iface.context(), "example.org", DnsQueryType::A) else {
        return;
    };
    let dh = sockets.add(resolver);
    let mut socket = tcp::Socket::new(
        tcp::SocketBuffer::new(vec![0; 4096]),
        tcp::SocketBuffer::new(vec![0; 1024]),
    );
    if socket
        .connect(iface.context(), (IpAddress::v4(10, 0, 2, 2), 18080), 49155)
        .is_err()
    {
        return;
    }
    let th = sockets.add(socket);
    let mut answer = vec![0; 6144];
    let mut len: usize = 0;
    let mut sent = false;
    let mut dns_done = false;
    let mut http = false;
    let start = timer::ticks();
    while timer::ticks() - start < 1200 {
        iface.poll(now(), &mut nic, &mut sockets);
        if !dns_done {
            match sockets.get_mut::<dns::Socket>(dh).get_query_result(query) {
                Ok(addrs) => {
                    dns_done = true;
                    if !addrs.is_empty() {
                        serial::send("DNS A OK\n")
                    }
                }
                Err(dns::GetQueryResultError::Failed) => {
                    dns_done = true;
                    serial::send("DNS FAILED\n")
                }
                Err(dns::GetQueryResultError::Pending) => {}
            }
        }
        let s = sockets.get_mut::<tcp::Socket>(th);
        if s.can_send() && !sent {
            let request = b"GET / HTTP/1.0\r\nHost: biz.test\r\n\r\n";
            sent = s.send_slice(request) == Ok(request.len());
        }
        if s.can_recv() && len < answer.len() {
            let got = s.recv_slice(&mut answer[len..]).unwrap_or(0);
            len += got;
            if !http {
                if let Some(body) = response(&answer[..len]) {
                    *page = Some(body.into());
                    serial::send("HTTP 200 OK\n");
                    http = true;
                    s.close();
                }
            }
        }
        if dns_done && http {
            break;
        }
        core::hint::spin_loop();
    }
}

fn response(bytes: &[u8]) -> Option<&str> {
    let (head, body) = core::str::from_utf8(bytes).ok()?.split_once("\r\n\r\n")?;
    let mut lines = head.lines();
    let mut status = lines.next()?.split_ascii_whitespace();
    if !matches!(status.next()?, "HTTP/1.0" | "HTTP/1.1") || status.next()? != "200" {
        return None;
    }
    let mut len = None;
    let mut html = false;
    for line in lines {
        let (key, value) = line.split_once(':')?;
        if key.eq_ignore_ascii_case("content-length") {
            if len.is_some() {
                return None;
            }
            len = Some(value.trim().parse::<usize>().ok()?);
        } else if key.eq_ignore_ascii_case("transfer-encoding") {
            return None;
        } else if key.eq_ignore_ascii_case("content-type") {
            html = value
                .split(';')
                .next()?
                .trim()
                .eq_ignore_ascii_case("text/html");
        }
    }
    (html && len? == body.len() && body.len() <= crate::vfs::LIMIT).then_some(body)
}
