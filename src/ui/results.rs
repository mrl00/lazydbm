use super::panel_block;
use crate::app::App;
use ratatui::{
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    widgets::{Cell, Row, Table},
    Frame,
};

pub fn render(frame: &mut Frame, area: Rect, app: &App, border_style: Style) {
    let Some(result) = &app.last_result else {
        let empty = ratatui::widgets::Paragraph::new("Nenhum resultado ainda.")
            .block(panel_block(" Resultados ", border_style));
        frame.render_widget(empty, area);
        return;
    };

    let header = Row::new(
        result
            .headers
            .iter()
            .map(|h| Cell::from(h.as_str()).style(Style::default().add_modifier(Modifier::BOLD))),
    );

    let rows = result.rows.iter().enumerate().map(|(i, row)| {
        let style = if i == result.selected_row {
            Style::default().fg(Color::Black).bg(Color::Yellow)
        } else {
            Style::default()
        };
        Row::new(row.iter().map(|c| Cell::from(c.as_str()))).style(style)
    });

    // largura de coluna igual pra todas por simplicidade; uma versão
    // melhor calcularia largura a partir do maior valor de cada coluna
    // (respeitando um teto, pra não estourar a tela).
    let widths = vec![Constraint::Percentage(100 / result.headers.len().max(1) as u16); result.headers.len()];

    let table = Table::new(rows, widths)
        .header(header)
        .block(panel_block(" Resultados ", border_style));

    frame.render_widget(table, area);
}
