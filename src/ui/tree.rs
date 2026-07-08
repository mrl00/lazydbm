use super::panel_block;
use crate::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{List, ListItem, ListState},
    Frame,
};

pub fn render(frame: &mut Frame, area: Rect, app: &App, border_style: Style) {
    let mut items: Vec<ListItem> = Vec::new();

    for schema in &app.schema.schemas {
        let marker = if schema.expanded { "▾" } else { "▸" };
        let table_count = schema.tables.len();
        items.push(ListItem::new(format!(
            "{marker} {} ({table_count} tabelas)",
            schema.name
        )));

        if schema.expanded {
            for table in &schema.tables {
                items.push(ListItem::new(format!(
                    "    {} ({} colunas)",
                    table.name,
                    table.columns.len()
                )));
            }
        }
    }

    let list = List::new(items)
        .block(panel_block(" Schema ", border_style))
        .highlight_style(Style::default().add_modifier(Modifier::BOLD).fg(Color::Yellow));

    let mut state = ListState::default();
    state.select(Some(app.schema.selected));

    frame.render_stateful_widget(list, area, &mut state);
}
