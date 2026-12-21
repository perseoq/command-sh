//! Interactive terminal UI for browsing the command library.
//!
//! The TUI renders on stderr so stdout stays clean for shell integration:
//! when the user selects a command, the template is written to stdout while
//! the UI is restored.

use crate::library::Library;
use crate::state;
use crate::template::extract_params;
use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::style::{
    Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
};
use crossterm::terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{execute, queue};
use std::io::{self, Write};

/// A command selected in the TUI.
#[derive(Debug, Clone)]
pub struct Selection {
    pub category: String,
    pub id: String,
    pub command: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Categories,
    Commands,
}

enum Action {
    Continue,
    Quit,
    Select(Selection),
}

struct App<'a> {
    library: &'a Library,
    screen: Screen,
    cat_index: usize,
    cmd_index: usize,
    scripts: Vec<(String, String)>,
}

impl<'a> App<'a> {
    fn new(library: &'a Library, initial_category: Option<&str>) -> Self {
        let cat_index = initial_category
            .and_then(|name| library.categories.iter().position(|c| c.category == name))
            .unwrap_or(0);
        Self {
            library,
            screen: Screen::Categories,
            cat_index,
            cmd_index: 0,
            scripts: Vec::new(),
        }
    }

    fn open_category(&mut self, index: usize) {
        if let Some(cat) = self.library.categories.get(index) {
            self.cat_index = index;
            self.scripts = Library::sorted_scripts(cat);
            self.cmd_index = 0;
            self.screen = Screen::Commands;
            let _ = state::set_active_category(&cat.category);
        }
    }

    fn handle(&mut self, code: KeyCode) -> Action {
        match self.screen {
            Screen::Categories => {
                let count = self.library.categories.len();
                match code {
                    KeyCode::Esc | KeyCode::Char('q') => Action::Quit,
                    KeyCode::Up | KeyCode::Char('k') => {
                        if self.cat_index > 0 {
                            self.cat_index -= 1;
                        }
                        Action::Continue
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        if self.cat_index + 1 < count {
                            self.cat_index += 1;
                        }
                        Action::Continue
                    }
                    KeyCode::Home => {
                        self.cat_index = 0;
                        Action::Continue
                    }
                    KeyCode::End => {
                        self.cat_index = count.saturating_sub(1);
                        Action::Continue
                    }
                    KeyCode::Enter => {
                        self.open_category(self.cat_index);
                        Action::Continue
                    }
                    _ => Action::Continue,
                }
            }
            Screen::Commands => {
                let count = self.scripts.len();
                match code {
                    KeyCode::Esc | KeyCode::Char('q') => Action::Quit,
                    KeyCode::Char(' ') | KeyCode::Backspace | KeyCode::Left => {
                        self.screen = Screen::Categories;
                        Action::Continue
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if self.cmd_index > 0 {
                            self.cmd_index -= 1;
                        }
                        Action::Continue
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        if self.cmd_index + 1 < count {
                            self.cmd_index += 1;
                        }
                        Action::Continue
                    }
                    KeyCode::PageUp => {
                        self.cmd_index = self.cmd_index.saturating_sub(10);
                        Action::Continue
                    }
                    KeyCode::PageDown => {
                        if count > 0 {
                            self.cmd_index = (self.cmd_index + 10).min(count - 1);
                        }
                        Action::Continue
                    }
                    KeyCode::Home => {
                        self.cmd_index = 0;
                        Action::Continue
                    }
                    KeyCode::End => {
                        self.cmd_index = count.saturating_sub(1);
                        Action::Continue
                    }
                    KeyCode::Enter => {
                        if let Some(cat) = self.library.categories.get(self.cat_index) {
                            if let Some((id, command)) = self.scripts.get(self.cmd_index) {
                                let _ = state::set_active_category(&cat.category);
                                return Action::Select(Selection {
                                    category: cat.category.clone(),
                                    id: id.clone(),
                                    command: command.clone(),
                                });
                            }
                        }
                        Action::Continue
                    }
                    _ => Action::Continue,
                }
            }
        }
    }
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(io::stderr(), LeaveAlternateScreen, Show);
    }
}

/// Run the interactive browser. Returns `Ok(None)` when the user quits.
pub fn run(library: &Library, initial_category: Option<&str>) -> io::Result<Option<Selection>> {
    let mut out = io::stderr();
    terminal::enable_raw_mode()?;
    if let Err(err) = execute!(out, EnterAlternateScreen, Hide) {
        let _ = terminal::disable_raw_mode();
        return Err(err);
    }
    let _guard = TerminalGuard;
    let mut app = App::new(library, initial_category);

    loop {
        draw(&mut out, &app)?;
        out.flush()?;
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => match app.handle(key.code) {
                Action::Continue => {}
                Action::Quit => return Ok(None),
                Action::Select(selection) => return Ok(Some(selection)),
            },
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn sanitize(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn fit(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let clean = sanitize(text);
    let chars: Vec<char> = clean.chars().collect();
    if chars.len() <= width {
        let mut result: String = chars.into_iter().collect();
        result.push_str(&" ".repeat(width - result.chars().count()));
        result
    } else if width == 1 {
        "…".to_string()
    } else {
        let mut result: String = chars[..width - 1].iter().collect();
        result.push('…');
        result
    }
}

struct LineStyle {
    fg: Option<Color>,
    bg: Option<Color>,
    bold: bool,
    highlight: bool,
}

impl LineStyle {
    fn plain() -> Self {
        Self {
            fg: None,
            bg: None,
            bold: false,
            highlight: false,
        }
    }

    fn title() -> Self {
        Self {
            fg: Some(Color::Cyan),
            bg: None,
            bold: true,
            highlight: false,
        }
    }

    fn section() -> Self {
        Self {
            fg: Some(Color::Yellow),
            bg: None,
            bold: true,
            highlight: false,
        }
    }

    fn selected() -> Self {
        Self {
            fg: None,
            bg: None,
            bold: true,
            highlight: true,
        }
    }

    fn detail() -> Self {
        Self {
            fg: Some(Color::Black),
            bg: Some(Color::Cyan),
            bold: true,
            highlight: false,
        }
    }
}

fn draw_line<W: Write>(
    out: &mut W,
    row: u16,
    width: usize,
    text: &str,
    style: &LineStyle,
) -> io::Result<()> {
    queue!(out, MoveTo(0, row))?;
    if style.highlight {
        queue!(out, SetAttribute(Attribute::Reverse))?;
    }
    if style.bold {
        queue!(out, SetAttribute(Attribute::Bold))?;
    }
    if let Some(color) = style.fg {
        queue!(out, SetForegroundColor(color))?;
    }
    if let Some(color) = style.bg {
        queue!(out, SetBackgroundColor(color))?;
    }
    queue!(
        out,
        Print(fit(text, width)),
        ResetColor,
        SetAttribute(Attribute::Reset)
    )
}

fn draw<W: Write>(out: &mut W, app: &App) -> io::Result<()> {
    let (cols, rows) = terminal::size().unwrap_or((80, 24));
    let width = cols.max(20) as usize - 1;
    let height = rows.max(6) as usize;

    queue!(out, MoveTo(0, 0), Clear(ClearType::All))?;

    draw_line(out, 0, width, "COM — Command Manager", &LineStyle::title())?;

    let footer_row = (height - 1) as u16;

    match app.screen {
        Screen::Categories => {
            let subtitle = format!(
                "{} categories · {} commands",
                app.library.categories.len(),
                app.library.total_commands()
            );
            draw_line(out, 1, width, &subtitle, &LineStyle::plain())?;
            draw_line(out, 3, width, "CATEGORIES", &LineStyle::section())?;

            let list_start = 4usize;
            let available = height.saturating_sub(list_start + 1);
            let offset = if available > 0 && app.cat_index >= available {
                app.cat_index + 1 - available
            } else {
                0
            };

            for (slot, index) in (offset..app.library.categories.len())
                .take(available)
                .enumerate()
            {
                let cat = &app.library.categories[index];
                let text = format!(
                    "{:>2}. {:<34} {:>4} commands",
                    index + 1,
                    cat.category,
                    cat.scripts.len()
                );
                let style = if index == app.cat_index {
                    LineStyle::selected()
                } else {
                    LineStyle::plain()
                };
                draw_line(out, (list_start + slot) as u16, width, &text, &style)?;
            }

            draw_line(
                out,
                footer_row,
                width,
                "Up/Down Navigate | Enter Open | Esc Quit",
                &LineStyle::plain(),
            )?;
        }
        Screen::Commands => {
            let cat = &app.library.categories[app.cat_index];
            let subtitle = format!(
                "Category: {} · {} commands",
                cat.category,
                app.scripts.len()
            );
            draw_line(out, 1, width, &subtitle, &LineStyle::plain())?;
            draw_line(out, 3, width, "COMMANDS", &LineStyle::section())?;

            let detail_height = if height >= 14 { 4usize } else { 0 };
            let detail_start = (height - 1).saturating_sub(detail_height);
            let list_start = 4usize;
            // Keep one blank row between the scrolling list and the detail panel.
            let list_bottom = detail_start.saturating_sub(1);
            let available = list_bottom.saturating_sub(list_start);

            let offset = if available > 0 && app.cmd_index >= available {
                app.cmd_index + 1 - available
            } else {
                0
            };

            for (slot, index) in (offset..app.scripts.len()).take(available).enumerate() {
                let (id, template) = &app.scripts[index];
                let text = format!("{id:>3}. {template}");
                let style = if index == app.cmd_index {
                    LineStyle::selected()
                } else {
                    LineStyle::plain()
                };
                draw_line(out, (list_start + slot) as u16, width, &text, &style)?;
            }

            if detail_height > 0 {
                if let Some((id, template)) = app.scripts.get(app.cmd_index) {
                    let params = extract_params(template);
                    let params_text = if params.is_empty() {
                        "none (ready to use)".to_string()
                    } else {
                        params
                            .iter()
                            .map(|p| format!("${{{p}}}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    draw_line(
                        out,
                        detail_start as u16,
                        width,
                        &format!("Selected: {id}. {template}"),
                        &LineStyle::detail(),
                    )?;
                    draw_line(
                        out,
                        (detail_start + 1) as u16,
                        width,
                        &format!("Parameters: {params_text}"),
                        &LineStyle::plain(),
                    )?;
                    draw_line(
                        out,
                        (detail_start + 2) as u16,
                        width,
                        "Missing parameters stay as ${name} so you can edit them in your prompt.",
                        &LineStyle::plain(),
                    )?;
                }
            }

            draw_line(
                out,
                footer_row,
                width,
                "Up/Down Navigate | Enter Select | Space/Backspace Back | Esc Quit",
                &LineStyle::plain(),
            )?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn fit_pads_and_truncates() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("abcdef", 1), "…");
        assert_eq!(fit("abc", 0), "");
    }

    #[test]
    fn fit_sanitizes_control_chars() {
        assert_eq!(fit("a\tb", 3), "a b");
    }
}
