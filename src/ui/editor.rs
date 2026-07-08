use crate::app::App;
use ratatui::{layout::Rect, style::Style, Frame};

pub fn render(frame: &mut Frame, area: Rect, app: &App, border_style: Style) {
    // O TextArea já tem seu próprio Block configurado no App::new()
    // Precisamos apenas ajustar a cor da borda baseado no foco
    let mut editor = app.sql_editor.clone();
    editor.set_block(
        ratatui::widgets::Block::default()
            .title(" SQL (Ctrl+Enter roda) ")
            .borders(ratatui::widgets::Borders::ALL)
            .border_style(border_style),
    );
    frame.render_widget(&editor, area);
}
