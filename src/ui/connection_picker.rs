use crate::app::App;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

/// Renderiza a tela completa de seleção de conexão.
/// Ocupa toda a area do frame — os três painéis principais não aparecem.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    // Layout raiz: [conteúdo] / [barra de status]
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(area);

    // Conteúdo: [título] / [lista ou formulário]
    let content = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // título
            Constraint::Min(0),   // lista ou formulário
        ])
        .split(root[0]);

    // Título centralizado
    render_title(frame, content[0]);

    // Lista de perfis ou formulário de nova conexão
    if app.picker.form_mode {
        render_form(frame, content[1], app);
    } else {
        render_profile_list(frame, content[1], app);
    }

    // Barra de instruções
    render_instructions(frame, root[1], app);
}

/// Renderiza o título da tela
fn render_title(frame: &mut Frame, area: Rect) {
    let title = Paragraph::new("lazydbm — Selecione uma Conexão")
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .alignment(ratatui::layout::Alignment::Center);
    frame.render_widget(title, area);
}

/// Renderiza a lista de perfis salvos
fn render_profile_list(frame: &mut Frame, area: Rect, app: &App) {
    let items: Vec<ListItem> = app
        .picker
        .profiles
        .iter()
        .enumerate()
        .map(|(i, profile)| {
            let style = if i == app.picker.selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(format!("{} ({})", profile.name, profile.database)).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(" Conexões Salvas ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)),
    );

    let mut state = ListState::default();
    state.select(Some(app.picker.selected));

    frame.render_stateful_widget(list, area, &mut state);
}

/// Renderiza o formulário de nova conexão
fn render_form(frame: &mut Frame, area: Rect, app: &App) {
    let form = &app.picker.form;

    // Layout do formulário: 3 campos + mensagem
    let fields = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // nome
            Constraint::Length(3), // url
            Constraint::Length(3), // database
            Constraint::Min(1),   // espaçamento
        ])
        .split(area);

    // Nome
    let name_style = if form.focused_field == 0 {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Gray)
    };
    let name_display = if form.name.is_empty() && form.focused_field == 0 {
        "<nome>".to_string()
    } else {
        form.name.clone()
    };
    let name_field = Paragraph::new(format!("Nome: {name_display}"))
        .style(name_style)
        .block(
            Block::default()
                .title(" Nome da Conexão ")
                .borders(Borders::ALL)
                .border_style(name_style),
        );
    frame.render_widget(name_field, fields[0]);

    // URL
    let url_style = if form.focused_field == 1 {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Gray)
    };
    let url_display = if form.url.is_empty() && form.focused_field == 1 {
        "<url>".to_string()
    } else {
        form.url.clone()
    };
    let url_field = Paragraph::new(format!("URL: {url_display}"))
        .style(url_style)
        .block(
            Block::default()
                .title(" URL de Conexão ")
                .borders(Borders::ALL)
                .border_style(url_style),
        );
    frame.render_widget(url_field, fields[1]);

    // Database
    let db_style = if form.focused_field == 2 {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Gray)
    };
    let db_display = if form.database.is_empty() && form.focused_field == 2 {
        "<database>".to_string()
    } else {
        form.database.clone()
    };
    let db_field = Paragraph::new(format!("Database: {db_display}"))
        .style(db_style)
        .block(
            Block::default()
                .title(" Nome do Database ")
                .borders(Borders::ALL)
                .border_style(db_style),
        );
    frame.render_widget(db_field, fields[2]);
}

/// Renderiza a barra de instruções na parte inferior
fn render_instructions(frame: &mut Frame, area: Rect, app: &App) {
    let text = if app.picker.form_mode {
        "Tab: alternar campo | Enter: conectar | Esc: cancelar"
    } else {
        "↑↓: navegar | Enter: conectar | n: nova conexão | q: sair"
    };

    let bar = Paragraph::new(text).style(Style::default().fg(Color::Black).bg(Color::Gray));
    frame.render_widget(bar, area);
}
