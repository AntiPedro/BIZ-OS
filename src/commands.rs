use crate::{
    memory,
    system::{self, System},
    terminal::{Terminal, GOLD, MINT, RED, SKY, WHITE},
};
use core::fmt::Write;

pub fn run(
    term: &mut Terminal<'_>,
    line: &str,
    sys: &mut System,
    frames: &mut memory::Frames,
    input: &mut crate::input::Input,
    fs: &mut crate::vfs::RamFs,
) {
    let line = line.trim_start();
    let (cmd, args) = line.split_once(' ').unwrap_or((line, ""));
    match cmd {
        "" => {}
        "play" => term.show(
            WHITE,
            &alloc::format!("{}\n", crate::audio::play(&mut sys.audio, fs, args.trim())),
        ),
        "help" => {
            term.show(SKY, "Available commands\n");
            term.show(WHITE,"help clear about version info memory echo\ntime uptime colors reboot shutdown panic\ngraphics display mouse exit tasks ps run kill\npriority heap df cpus devices wc run sum.biz\n");
            term.show(WHITE,"ls cat mkdir write copy move trash restore\nweb browse calc beep play video apps install uninstall\nsync whoami profile owner | profile guest\n");
            term.show(GOLD, "panic stops the kernel until reset.\n");
        }
        "run" if args.trim().ends_with(".biz") => match crate::biz::run(fs, args.trim()) {
            Ok(pid) => {
                let _ = writeln!(term, "Started PID {pid}");
            }
            Err(reason) => {
                let _ = writeln!(term, "{reason}");
            }
        },
        "priority" | "ps" | "run" | "kill" => crate::process::command(cmd, args, term),
        "graphics" => {
            if !crate::graphics::run(term.screen, frames, input, sys) {
                term.show(RED, "Insufficient graphics buffer capacity.\n");
            }
        }
        "display" => {
            let screen = term.screen;
            screen.describe(term);
        }
        "mouse" => {
            if let Some(id) = input.mouse.id {
                let p = input.mouse.state;
                let _ = writeln!(
                    term,
                    "PS/2 mouse ID {id} wheel={}\nX {} Y {} buttons={} scroll={}",
                    id != 0,
                    p.x,
                    p.y,
                    p.buttons,
                    p.wheel
                );
            } else {
                term.show(RED, "PS/2 mouse unavailable.\n")
            }
        }
        "exit" => term.show(WHITE, "Already in terminal mode.\n"),
        "clear" => term.clear(),
        "about" => term.show(
            SKY,
            "Bız OS - an independent Rust kernel.\nBız Terminal / Copyright © 2026 Bız OS\n",
        ),
        "version" => term.show(SKY, "Bız OS Kernel v0.25.0\n"),
        "info" => term.show(
            WHITE,
            if input.ps2 {
                "Bız OS / x86_64 / UEFI / Limine\nPS/2 polling / US keyboard\n"
            } else {
                "Bız OS / x86_64 / UEFI / Limine\nCOM1 fallback\n"
            },
        ),
        "memory" => {
            let _ = writeln!(term,
                "Mapped RAM: {} KiB\nUsable at boot: {} KiB\nFrame pool used: {} KiB\nFree frames: {} KiB\nHeap blocks used: {} KiB",
                frames.mapped / 1024, frames.usable / 1024, frames.used / 1024,
                (frames.usable - frames.used) / 1024, crate::heap::used() / 1024);
        }
        #[cfg(feature = "fault-tests")]
        "probe-pf" => crate::interrupts::probe(true),
        #[cfg(feature = "fault-tests")]
        "probe-gp" => crate::interrupts::probe(false),
        #[cfg(feature = "fault-tests")]
        "probe-stack" => crate::interrupts::stack_probe(),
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
        "wc" => {
            use crate::vfs::Vfs;
            if let Some(bytes) = crate::tools::lookup(fs, args.trim())
                .and_then(|id| fs.open(id, false).ok())
                .and_then(|handle| fs.read(handle).ok())
            {
                let (lines, zeros, remote) = crate::smp::analyze(bytes);
                let _ = writeln!(
                    term,
                    "bytes={} newlines={lines} nul={zeros} AP blocks={remote}",
                    bytes.len()
                );
            } else {
                term.show(RED, "wc <file>\n");
            }
        }
        "devices" => crate::devices::report(term),
        "cpus" => crate::smp::stats(term),
        "df" => {
            let _ = writeln!(
                term,
                "Snapshot sectors required={} limit=432",
                fs.snapshot_sectors()
            );
            let _ = writeln!(
                term,
                "RAM VFS bytes used={} quota={} file_max={}",
                fs.total(),
                crate::vfs::QUOTA,
                crate::vfs::FILE_BYTES
            );
        }
        "heap" => {
            let _ = writeln!(
                term,
                "Heap bytes used={} active={} mapped={}",
                crate::heap::used(),
                crate::heap::active(),
                crate::heap::CAPACITY
            );
        }
        "tasks" => sys.scheduler.report(term),
        "uptime" => {
            if let Some(seconds) = sys.clock.seconds() {
                let _ = writeln!(
                    term,
                    "Uptime: {seconds} s\nPIT ticks: {}",
                    crate::timer::ticks()
                );
            } else {
                term.show(RED, "PM timer unavailable.\n")
            }
        }
        "colors" => {
            for i in 0..16 {
                term.show(palette256(i), "##");
            }
            term.show(WHITE, "\n");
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
        _ => crate::tools::command(term, fs, cmd, args),
    }
}

include!("../third_party/GoldenGate/palette.rs");
