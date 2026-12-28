use crate::{
    memory,
    system::{self, System},
    terminal::{Terminal, GOLD, MINT, RED, SKY, WHITE},
};
use core::fmt::Write;

pub fn run(term: &mut Terminal<'_>, line: &str, sys: &System) {
    let line = line.trim_start();
    let (cmd, args) = line.split_once(' ').unwrap_or((line, ""));
    match cmd {
        "" => {}
        "help" => {
            term.show(SKY, "Available commands\n");
            term.show(WHITE,"help clear about version info memory echo\ntime uptime colors reboot shutdown panic\n");
            term.show(GOLD, "panic stops the kernel until reset.\n");
        }
        "clear" => term.clear(),
        "about" => term.show(
            SKY,
            "Bız OS - an independent Rust kernel.\nBız Terminal / Copyright © 2026 Bız OS\n",
        ),
        "version" => term.show(SKY, "Bız OS Kernel v0.2\n"),
        "info" => term.show(
            WHITE,
            "Bız OS / x86_64 / UEFI / Limine\nPS/2 polling / US keyboard\n",
        ),
        "memory" => {
            if let Some((ram, usable)) = memory::totals() {
                let _ = writeln!(
                    term,
                    "Mapped RAM: {} KiB\nUsable at boot: {} KiB",
                    ram / 1024,
                    usable / 1024
                );
            } else {
                term.show(RED, "Memory map unavailable.\n")
            }
        }
        "echo" => {
            let _ = writeln!(term, "{args}");
        }
        "time" => {
            if let Some((h, m, s)) = system::time() {
                let _ = writeln!(term, "RTC: {h:02}:{m:02}:{s:02}");
            } else {
                term.show(RED, "RTC unavailable.\n")
            }
        }
        "uptime" => {
            if let Some(seconds) = sys.uptime() {
                let _ = writeln!(term, "Uptime: {seconds} s");
            } else {
                term.show(RED, "PM timer unavailable.\n")
            }
        }
        "colors" => {
            for (ink, name) in [
                (SKY, "Sky "),
                (WHITE, "White "),
                (MINT, "Mint "),
                (GOLD, "Gold "),
                (RED, "Red\n"),
            ] {
                term.show(ink, name)
            }
        }
        "reboot" | "shutdown" => {
            if cmd == "reboot" {
                sys.reboot()
            } else {
                sys.shutdown()
            }
            for _ in 0..100000 {
                core::hint::spin_loop()
            }
            term.show(RED, "Q35 power request did not complete.\n");
        }
        "panic" => panic!("Controlled terminal panic"),
        _ => term.show(RED, "Unknown command. Type 'help'.\n"),
    }
}
