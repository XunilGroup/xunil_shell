use alloc::string::{String, ToString};
use core::fmt::{self, Write};
use spin::Mutex;
use xunil::{
    graphics::{font_render::render_text, framebuffer::WindowFrameBuffer, rgb},
    io::window::set_dirty,
};

pub struct ConsoleWriter<'a> {
    pub console: &'a mut Console,
    pub fb_width: usize,
    pub fb_height: usize,
}

impl Write for ConsoleWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.console.print(s, self.fb_width, self.fb_height);
        Ok(())
    }
}

pub struct Console {
    pub font_size: usize,
    text: String,
    dirty: bool,
}

impl Console {
    pub fn new() -> Console {
        Console {
            text: String::new(),
            font_size: 1,
            dirty: false,
        }
    }

    pub fn print(&mut self, text: &str, fb_width: usize, fb_height: usize) {
        if text == "\x1b[2J" {
            self.text.clear();
            return;
        }

        let max_height = fb_height / (12 * self.font_size);
        let max_width = fb_width / (8 * self.font_size);

        for ch in text.chars() {
            if ch == '\n' {
                self.text.push('\n');
                continue;
            }

            let line_len = self
                .text
                .rsplit('\n')
                .next()
                .map(|l| l.chars().count())
                .unwrap_or(0);

            if line_len >= max_width {
                self.text.push('\n');
            }

            self.text.push(ch);
        }

        let lines = self.text.lines().count();

        if lines > max_height {
            let remove = lines - max_height;
            let mut split = 0;

            for (i, c) in self.text.char_indices() {
                if c == '\n' {
                    split += 1;
                    if split == remove {
                        self.text = self.text[i + 1..].to_string();
                        break;
                    }
                }
            }
        }

        self.dirty = true;
    }

    pub fn render(&mut self, fb: &mut WindowFrameBuffer) {
        if self.dirty {
            fb.clear(rgb(0, 0, 0));
            self.dirty = false;
            render_text(fb, 0, 0, &self.text, self.font_size, rgb(255, 255, 255), 0);
            set_dirty();
        }
    }

    pub fn clear(&mut self) {
        self.dirty = true;
        self.text.clear();
    }
}

pub static CONSOLE: Mutex<Option<Console>> = Mutex::new(None);

pub fn init_console() {
    *CONSOLE.lock() = Some(Console::new());
}

pub fn with_console<F: FnOnce(&mut Console)>(f: F) {
    let mut guard = CONSOLE.lock();
    if let Some(sc) = guard.as_mut() {
        f(sc);
    }
}
