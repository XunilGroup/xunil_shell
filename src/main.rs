#![no_std]
#![no_main]

use core::{fmt::Write, str::from_utf8, sync::atomic::AtomicUsize};
use xunil::{
    graphics::framebuffer::WindowFrameBuffer,
    io::{
        file::{
            DirEntry, OpenFlags, SEEK_END, SEEK_SET, fclose, fopen, fread, fseek, ftell, fwrite,
            getdents64,
        },
        input::{KEY_ENTER, KeyboardEvent, kbd_read},
        time::sleep_ms,
        window::request_window_rust,
    },
    syscall::{XUNIL_EXECVE, syscall1},
};

extern crate alloc;

use alloc::{
    ffi::CString,
    format,
    string::{String, ToString},
    vec::Vec,
};

pub mod console;

use alloc::vec;

use crate::console::{ConsoleWriter, init_console, with_console};

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        $crate::_print(core::format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! println {
    () => {
        $crate::_print(core::format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::_print(core::format_args!("{}\n", core::format_args!($($arg)*)))
    };
}

#[doc(hidden)]
pub fn _print(args: core::fmt::Arguments) {
    with_console(|mut console| {
        let mut writer = ConsoleWriter {
            console: &mut console,
            fb_width: FB_WIDTH.load(core::sync::atomic::Ordering::Relaxed),
            fb_height: FB_HEIGHT.load(core::sync::atomic::Ordering::Relaxed),
        };
        let _ = writer.write_fmt(args);
    });
}

pub static FB_WIDTH: AtomicUsize = AtomicUsize::new(0);
pub static FB_HEIGHT: AtomicUsize = AtomicUsize::new(0);

fn run_command(input: &String) -> i32 {
    let argument_vec: Vec<&str> = input.split_ascii_whitespace().collect();
    if let Some((command, args)) = argument_vec.split_first() {
        println!("");
        match command {
            &"echo" => {
                println!("{}", args.join(" "));
            }
            &"read" => {
                if args.is_empty() {
                    println!("usage: read <file>");
                    return -1;
                }

                let file = fopen(
                    CString::new(args[0]).unwrap_or_default().as_ptr() as *const i8,
                    0,
                );

                if file.is_null() {
                    println!("fopen failed");
                    return -1;
                }

                fseek(file, 0, SEEK_END);
                let size = ftell(file);
                if size < 0 {
                    println!("ftell failed");
                    return -1;
                }
                fseek(file, 0, SEEK_SET);

                let size = size as usize;

                if size == 0 {
                    println!("(empty file)");
                    fclose(file);
                    return 0;
                }

                let mut buf = vec![0u8; size];

                let items = fread(buf.as_mut_ptr(), size, 1, file);
                if items == 0 {
                    println!("fread failed/empty");
                    return -1;
                }

                let text = core::str::from_utf8(&buf[..size]).unwrap_or("<non-utf8>");
                println!("{}", text);

                fclose(file);
            }
            &"run" => {
                unsafe {
                    let _ = syscall1(
                        XUNIL_EXECVE,
                        CString::new(args[0]).unwrap_or_default().as_ptr() as *const u8 as isize,
                    )
                    .to_string()
                    .as_str();
                };
            }
            &"write" => {
                if args.is_empty() {
                    println!("usage: write <file> <content> (DOESNT WORK!)");
                    return -1;
                }

                let file = fopen(
                    CString::new(args[0]).unwrap_or_default().as_ptr() as *const i8,
                    (OpenFlags::O_WRONLY | OpenFlags::O_CREAT | OpenFlags::O_TRUNC).bits(),
                );

                if file.is_null() {
                    println!("fopen failed");
                    return -1;
                }

                let c_string = CString::new(args[1]).unwrap_or_default();

                fwrite(c_string.as_ptr() as *mut u8, 1, args[1].len(), file);

                fclose(file);
            }
            &"ls" => {
                let mut directory = "/";

                if !args.is_empty() {
                    directory = args[0];
                }

                let mut dir_entries = Vec::<DirEntry>::with_capacity(255);
                let fd = fopen(
                    CString::new(directory).unwrap_or_default().as_ptr() as *const i8,
                    0,
                );
                let dir_entries_count = getdents64(
                    fd as i64,
                    dir_entries.as_mut_ptr() as *mut i8,
                    (255 * size_of::<DirEntry>()) as u64,
                );

                fclose(fd);

                if dir_entries_count < 1 {
                    println!("getdents64 failed");
                    return -1;
                }

                unsafe {
                    dir_entries.set_len(dir_entries_count as usize);
                }

                let mut out = String::new();

                for dir_entry in dir_entries.iter() {
                    if let Some(name) =
                        from_utf8(&dir_entry.name[0..dir_entry.name_len as usize]).ok()
                    {
                        out.push_str(format!("{} ", name).as_str());
                    }
                }

                println!("{}", out);
            }
            &"help" => {
                println!(
                    "run <file> - Runs an ELF from VFS (currently doomgeneric, shell, badapple)\nread <file> - reads file content\nwrite <file> <content> - writes content to file\nls - lists the current or the given directory\nhelp - shows this help message"
                )
            }
            _ => {
                println!("{}: Command not found", input);
                return -1;
            }
        }

        return 0;
    } else {
        println!("{}: Syntax Error", input);
        return -1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    let mut kbd_events: [KeyboardEvent; 16] = [KeyboardEvent::default(); 16];
    let mut command = String::new();

    let window = unsafe { request_window_rust(320, 240, "Shell".to_string()) };
    let mut window_fb = WindowFrameBuffer::from_window(&window);
    FB_WIDTH.store(
        window_fb.width.clone(),
        core::sync::atomic::Ordering::Relaxed,
    );
    FB_HEIGHT.store(
        window_fb.height.clone(),
        core::sync::atomic::Ordering::Relaxed,
    );

    init_console();

    loop {
        print!("> ");

        loop {
            unsafe { sleep_ms(1000 / 90) };

            with_console(|console| console.render(&mut window_fb));
            if kbd_events.len() != 16 {
                // make sure we dont cause memory overwrite errors because the buffer isnt 16 KeyboardEvents long
                kbd_events = [KeyboardEvent::default(); 16];
            }

            let n = unsafe { kbd_read(kbd_events.as_mut_ptr(), 16) };

            if n <= 0 {
                continue;
            }

            let mut should_return = false;

            for i in 0..(n as usize) {
                let event = kbd_events[i];

                if event.state != 0 {
                    continue;
                }

                if event.key == KEY_ENTER as u16 {
                    run_command(&command);
                    should_return = true;
                    break;
                }

                if event.unicode != 0 {
                    command.push(event.unicode as u8 as char);
                    print!("{}", event.unicode as u8 as char);

                    if command.len() >= 256 {
                        run_command(&command);
                        should_return = true;
                        break;
                    }
                }
            }

            if should_return {
                command.clear();
                println!("");
                break;
            }
        }
    }
}
