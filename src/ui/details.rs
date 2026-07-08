use super::panel_block;
use crate::{app::App, db::SelectedInfo};
use ratatui::{
    layout::Rect,
    style::Style,
    widgets::{Paragraph, Wrap},
    Frame,
};

pub fn render(frame: &mut Frame, area: Rect, app: &App, border_style: Style) {
    let content = match app.schema.selected_info() {
        Some(SelectedInfo::Schema { name, tables }) => {
            let mut lines = vec![
                format!("Schema: {name}"),
                format!("Tabelas: {}", tables.len()),
                String::new(),
                "Tabelas:".into(),
            ];
            for t in tables {
                lines.push(format!("  {} ({} colunas)", t.name, t.columns.len()));
            }
            lines.join("\n")
        }
        Some(SelectedInfo::Table {
            schema,
            name,
            columns,
        }) => {
            let mut lines = vec![
                format!("Tabela: {schema}.{name}"),
                format!("Colunas: {}", columns.len()),
                String::new(),
            ];
            for col in columns {
                let mut tags = Vec::new();
                if col.is_pk {
                    tags.push("PK");
                }
                if col.fk_references.is_some() {
                    tags.push("FK");
                }
                let tag_str = if tags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", tags.join(", "))
                };

                let nullable = if col.nullable { " NULL" } else { " NOT NULL" };
                let default = col
                    .default
                    .as_ref()
                    .map(|d| format!(" DEFAULT {d}"))
                    .unwrap_or_default();
                let fk_ref = col
                    .fk_references
                    .as_ref()
                    .map(|r| format!(" → {r}"))
                    .unwrap_or_default();

                lines.push(format!(
                    "  {} {}{}{}{}{}",
                    col.name, col.data_type, nullable, default, tag_str, fk_ref
                ));
            }
            lines.join("\n")
        }
        None => "Nenhum item selecionado".into(),
    };

    let paragraph = Paragraph::new(content)
        .block(panel_block(" Detalhes ", border_style))
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, area);
}
