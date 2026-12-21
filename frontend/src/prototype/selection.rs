//! Mouse selection uses the visible terminal cells, including wrapping and wide glyphs.
use super::view::Modal;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{buffer::Buffer, layout::Rect, style::Modifier};
use std::io::{self, Write};
use std::process::{Command, Stdio};
use unicode_width::UnicodeWidthStr;

#[derive(Default)]
pub(super) struct Selection {
    visible: Buffer,
    panel: Option<Modal>,
    // Row first so the tuple order follows the text.
    drag: Option<((u16, u16), (u16, u16))>,
    copied: Option<String>,
}

impl Selection {
    pub(super) fn cancel(&mut self) {
        self.drag = None;
    }

    pub(super) fn render(&mut self, screen: &mut Buffer, area: Rect, panel: Modal) {
        if self.visible.area != area || self.panel != Some(panel) {
            self.cancel();
            self.visible = Buffer::empty(area);
            self.panel = Some(panel);
        }
        if let Some((a, b)) = self.drag {
            // Keep the selection stable if agent output arrives during a drag.
            for pos in area.positions() {
                screen[pos].clone_from(&self.visible[pos]);
            }
            self.walk(a, b, |x, y, symbol| {
                for col in x..x
                    .saturating_add(symbol.width().max(1) as u16)
                    .min(area.right())
                {
                    screen[(col, y)].modifier.insert(Modifier::REVERSED);
                }
            });
        } else {
            for pos in area.positions() {
                self.visible[pos].clone_from(&screen[pos]);
            }
        }
    }

    fn walk(&self, a: (u16, u16), b: (u16, u16), mut visit: impl FnMut(u16, u16, &str)) {
        let (start, end) = (a.min(b), a.max(b));
        let area = self.visible.area;
        for y in start.0..=end.0 {
            let mut x = area.x;
            while x < area.right() {
                let symbol = self.visible[(x, y)].symbol();
                let next = x.saturating_add(symbol.width().max(1) as u16);
                if (y, next - 1) >= start && (y, x) <= end {
                    visit(x, y, symbol);
                }
                x = next;
            }
        }
    }

    pub(super) fn mouse(&mut self, mouse: MouseEvent, panel: Modal) -> bool {
        let area = self.visible.area;
        if area.is_empty() || self.panel != Some(panel) {
            self.cancel();
            return false;
        }
        let point = (
            mouse.row.clamp(area.y, area.bottom() - 1),
            mouse.column.clamp(area.x, area.right() - 1),
        );
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left)
                if area.contains((mouse.column, mouse.row).into()) =>
            {
                self.drag = Some((point, point));
            }
            MouseEventKind::Drag(MouseButton::Left) if self.drag.is_some() => {
                self.drag.as_mut().unwrap().1 = point;
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let Some((start, _)) = self.drag.take() else {
                    return false;
                };
                if start != point {
                    let mut rows = Vec::new();
                    let first_row = start.0.min(point.0);
                    self.walk(start, point, |_, y, symbol| {
                        let line = (y - first_row) as usize;
                        if line == rows.len() {
                            rows.push(String::new());
                        }
                        rows[line].push_str(symbol);
                    });
                    let text = rows
                        .iter()
                        .map(|s| s.trim_end_matches(' '))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !text.trim().is_empty() {
                        self.copied = Some(text);
                    }
                }
            }
            _ => {
                self.cancel();
                return false;
            }
        }
        true
    }

    pub(super) fn take_copy(&mut self) -> Option<String> {
        self.copied.take()
    }
}

pub(super) fn copy(text: &str, terminal: &mut impl Write) -> io::Result<()> {
    // Local helpers work in terminals that ignore OSC 52, including multiplexed views.
    if std::env::var_os("SSH_CONNECTION").is_none() {
        for (display, program, args) in [
            (
                "WAYLAND_DISPLAY",
                "wl-copy",
                &["--type", "text/plain;charset=utf-8"][..],
            ),
            ("DISPLAY", "xclip", &["-selection", "clipboard", "-in"][..]),
        ] {
            if std::env::var_os(display).is_none() {
                continue;
            }
            if let Ok(mut child) = Command::new(program)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                let written = child
                    .stdin
                    .take()
                    .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
                if child.wait().is_ok_and(|status| status.success()) && written {
                    return Ok(());
                }
            }
        }
    }
    crossterm::execute!(
        terminal,
        crossterm::clipboard::CopyToClipboard::to_clipboard_from(text)
    )
}
