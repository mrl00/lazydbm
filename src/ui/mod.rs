mod connection_picker;
mod details;
mod editor;
mod results;
mod tree;

use crate::app::{App, AppMode, Focus};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn draw(frame: &mut Frame, app: &App) {
    // Se estamos no modo ConnectionPicker, desenha só essa tela
    if app.mode == AppMode::ConnectionPicker {
        connection_picker::render(frame, frame.area(), app);
        return;
    }

    // Modo Main: layout normal com os três painéis
    // layout raiz: [conteúdo principal] / [barra de status]
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(frame.area());

    // conteúdo principal: [árvore de schema + detalhes] / [editor + resultados]
    let main = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25), Constraint::Percentage(75)])
        .split(root[0]);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(main[0]);

    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(main[1]);

    tree::render(frame, left[0], app, focused_border(app, Focus::SchemaTree));
    details::render(frame, left[1], app, focused_border(app, Focus::SchemaTree));
    editor::render(frame, right[0], app, focused_border(app, Focus::SqlEditor));
    results::render(frame, right[1], app, focused_border(app, Focus::ResultsTable));

    render_status_bar(frame, root[1], app);
}

/// Cor de borda: destaca o painel que está com foco.
fn focused_border(app: &App, panel: Focus) -> Style {
    if app.focus == panel {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    }
}

fn render_status_bar(frame: &mut Frame, area: Rect, app: &App) {
    let text = app
        .status_message
        .clone()
        .unwrap_or_else(|| "Tab: trocar painel | Ctrl+Enter: rodar query | q: sair".into());

    let bar = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::Gray));
    frame.render_widget(bar, area);
}

/// helper compartilhado pelos painéis pra montar o `Block` com título e borda
pub(crate) fn panel_block(title: &str, border_style: Style) -> Block<'_> {
    Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(border_style)
}
