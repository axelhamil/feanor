use std::io;
use std::os::fd::AsFd;
use std::time::Duration;

use feanor_kit::InteractError;
use feanor_kit::interrupt::Flag;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Flex, Layout, Margin, Position, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block as Border, Gauge, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use crate::app::ports::Screens;
use crate::domain::event::Key;
use crate::domain::view::{Block, Row, View};

const POLL_INTERVAL: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 200_000_000,
};
const ACCENT: Color = Color::Cyan;
const ALERT: Color = Color::Yellow;
const MARK: &str = "> ";
const GAP: usize = 2;

pub struct FullScreen {
    terminal: DefaultTerminal,
    interrupt: Flag,
}

impl FullScreen {
    pub fn open(interrupt: Flag) -> io::Result<Self> {
        Ok(Self {
            terminal: ratatui::try_init()?,
            interrupt,
        })
    }
}

impl Drop for FullScreen {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

impl Screens for FullScreen {
    fn draw(&mut self, view: &View) -> io::Result<()> {
        self.terminal.draw(|canvas| render(canvas, view))?;
        Ok(())
    }

    fn key(&mut self) -> Result<Key, InteractError> {
        loop {
            self.interrupt.checkpoint()?;
            if !event::poll(Duration::ZERO)? {
                wait_for_input(io::stdin())?;
                continue;
            }
            match event::read()? {
                Event::Key(pressed) if pressed.kind != KeyEventKind::Release => {
                    if let Some(key) = key(pressed) {
                        return Ok(key);
                    }
                }
                Event::Resize(..) => self.terminal.autoresize()?,
                _ => {}
            }
        }
    }
}

fn wait_for_input(input: impl AsFd) -> Result<(), InteractError> {
    let mut inputs = [PollFd::new(&input, PollFlags::IN)];
    match poll(&mut inputs, Some(&POLL_INTERVAL)) {
        Ok(_) | Err(Errno::INTR) => {}
        Err(error) => return Err(io::Error::from(error).into()),
    }
    let is_gone = PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL;
    if inputs
        .iter()
        .any(|input| input.revents().intersects(is_gone))
    {
        return Err(InteractError::Closed);
    }
    Ok(())
}

fn key(pressed: KeyEvent) -> Option<Key> {
    let with_control = pressed.modifiers.contains(KeyModifiers::CONTROL)
        && !pressed.modifiers.contains(KeyModifiers::ALT);
    Some(match pressed.code {
        KeyCode::Char('c') if with_control => Key::Quit,
        KeyCode::Char('h') if with_control => Key::Erase,
        KeyCode::Char(_) if with_control => return None,
        KeyCode::Char(typed) => Key::Typed(typed),
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Tab => Key::Next,
        KeyCode::BackTab => Key::Previous,
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Back,
        KeyCode::Backspace | KeyCode::Delete => Key::Erase,
        _ => return None,
    })
}

fn render(canvas: &mut Frame, view: &View) {
    let position = view
        .position
        .map_or_default(|(step, steps)| format!(" {step}/{steps} "));
    let help = if view.help.is_empty() {
        String::new()
    } else {
        format!(" {} ", view.help)
    };
    let border = Border::bordered()
        .border_style(Style::new().fg(ACCENT))
        .title(format!(" {} ", view.header).bold())
        .title(Line::from(position).right_aligned())
        .title_bottom(Line::from(help).centered());
    let inside = border.inner(canvas.area()).inner(Margin::new(2, 1));
    canvas.render_widget(border, canvas.area());

    let intro = wrapped(&view.intro);
    let intro_height = height(&view.intro, inside.width);
    let message_height = height(&view.message, inside.width).max(1);
    let [title, intro_area, body, message] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(intro_height + 1),
        Constraint::Fill(1),
        Constraint::Length(message_height),
    ])
    .areas(inside);
    canvas.render_widget(Line::from(view.title.as_str()).bold().fg(ACCENT), title);
    canvas.render_widget(intro, intro_area);
    render_blocks(canvas, body, &view.blocks);
    canvas.render_widget(wrapped(&view.message).fg(ALERT), message);
}

fn wrapped(text: &str) -> Paragraph<'_> {
    Paragraph::new(text).wrap(Wrap { trim: true })
}

fn height(text: &str, width: u16) -> u16 {
    let mut lines: u16 = 0;
    let mut used = usize::from(width);
    for word in text.split_whitespace() {
        let length = word.chars().count();
        if used + 1 + length > usize::from(width) {
            lines += 1;
            used = length;
        } else {
            used += 1 + length;
        }
    }
    lines
}

fn render_blocks(canvas: &mut Frame, area: Rect, blocks: &[Block]) {
    let areas = Layout::vertical(blocks.iter().map(|block| room(block, area.width)))
        .flex(Flex::Start)
        .split(area);
    let label_width = blocks.iter().map(label_width).max().unwrap_or_default();
    for (block, area) in blocks.iter().zip(areas.iter()) {
        match block {
            Block::List { rows, selected } => render_list(canvas, *area, rows, *selected),
            Block::Field {
                label,
                value,
                focused,
            } => render_field(canvas, *area, (label, label_width), value, *focused),
            Block::Gauge(percent) => {
                let gauge = Gauge::default().percent(*percent).gauge_style(ACCENT);
                canvas.render_widget(gauge, line_of(*area));
            }
            Block::Text(lines) => {
                let text = Text::from_iter(lines.iter().map(String::as_str));
                canvas.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), *area);
            }
        }
    }
}

fn label_width(block: &Block) -> usize {
    match block {
        Block::Field { label, .. } => label.chars().count(),
        _ => 0,
    }
}

fn room(block: &Block, width: u16) -> Constraint {
    match block {
        Block::List { rows, .. } => {
            let lines_of_a_row = if fits(rows, width) { 1 } else { 2 };
            let lines = u16::try_from(rows.len() * lines_of_a_row).unwrap_or(u16::MAX);
            Constraint::Max(lines.saturating_add(1))
        }
        Block::Field { .. } | Block::Gauge(_) => Constraint::Length(2),
        Block::Text(_) => Constraint::Fill(1),
    }
}

fn line_of(area: Rect) -> Rect {
    Rect { height: 1, ..area }
}

fn widest(rows: &[Row], part: impl Fn(&Row) -> &str) -> usize {
    rows.iter()
        .map(|row| part(row).chars().count())
        .max()
        .unwrap_or_default()
}

fn fits(rows: &[Row], width: u16) -> bool {
    let needed =
        MARK.len() + widest(rows, |row| &row.label) + GAP + widest(rows, |row| &row.detail);
    needed <= usize::from(width)
}

fn render_list(canvas: &mut Frame, area: Rect, rows: &[Row], selected: Option<usize>) {
    let label_width = widest(rows, |row| &row.label);
    let on_one_line = fits(rows, area.width);
    let items = rows.iter().map(|row| {
        let Row { label, detail } = row;
        if on_one_line {
            return ListItem::new(format!("{label:label_width$}  {detail}"));
        }
        ListItem::new(Text::from_iter([label.clone(), format!("  {detail}")]))
    });
    let list = List::new(items)
        .highlight_symbol(MARK)
        .highlight_style(Style::new().fg(ACCENT).bold());
    let area = Rect {
        height: area.height.saturating_sub(1),
        ..area
    };
    canvas.render_stateful_widget(
        list,
        area,
        &mut ListState::default().with_selected(selected),
    );
}

fn render_field(
    canvas: &mut Frame,
    area: Rect,
    (label, label_width): (&str, usize),
    value: &str,
    focused: bool,
) {
    let mark = if focused { MARK } else { "  " };
    let prefix = format!("{mark}{label:label_width$}: ");
    let prefix_width = prefix.chars().count();
    let room = usize::from(area.width).saturating_sub(prefix_width + 1);
    let length = value.chars().count();
    let shown: String = value.chars().skip(length.saturating_sub(room)).collect();

    let style = if focused {
        Style::new().fg(ACCENT).bold()
    } else {
        Style::new()
    };
    canvas.render_widget(
        Line::from(vec![Span::styled(prefix, style), shown.into()]),
        line_of(area),
    );
    if focused {
        let column = prefix_width + length.min(room);
        let column = u16::try_from(column).unwrap_or(area.width);
        canvas.set_cursor_position(Position::new(area.x + column, area.y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_that_went_away_ends_the_wait_for_a_key() {
        let (terminal, its_other_end) = io::pipe().unwrap();
        assert!(wait_for_input(&terminal).is_ok());

        drop(its_other_end);

        assert!(matches!(
            wait_for_input(&terminal),
            Err(InteractError::Closed)
        ));
    }
}
