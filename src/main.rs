mod app;
mod db;
mod event;
mod ui;

use app::{App, DbResult};
use color_eyre::Result;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

    // --- setup do terminal ---
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // --- estado da aplicação ---
    let mut app = App::new();

    // canal dedicado pra eventos do terminal (roda numa thread separada)
    let (event_tx, mut event_rx) = mpsc::unbounded_channel::<event::Event>();
    std::thread::spawn(move || loop {
        if let Ok(evt) = event::next_event() {
            let _ = event_tx.send(evt);
        }
    });

    // --- loop principal (Model -> Update -> View) ---
    let result = run_app(&mut terminal, &mut app, &mut event_rx).await;

    // --- restaura o terminal, aconteça o que acontecer ---
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result
}

async fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    event_rx: &mut mpsc::UnboundedReceiver<event::Event>,
) -> Result<()> {
    let (tx, mut rx) = mpsc::unbounded_channel::<DbResult>();

    loop {
        terminal.draw(|frame| ui::draw(frame, app))?;

        tokio::select! {
            // eventos do terminal
            Some(event) = event_rx.recv() => {
                if let Some(action) = app.handle_event(event) {
                    if let Some(action) = app.dispatch(action) {
                        spawn_db_action(&tx, action, app.pool.clone());
                    }
                }
            }

            // resultados de operações async do banco
            Some(result) = rx.recv() => {
                match &result {
                    DbResult::Connected(Ok(_), _) => {
                        app.apply_result(result);
                        spawn_db_action(&tx, app::Action::LoadSchema(false), app.pool.clone());
                    }
                    _ => {
                        if let Some(action) = app.apply_result(result) {
                            if let Some(action) = app.dispatch(action) {
                                spawn_db_action(&tx, action, app.pool.clone());
                            }
                        }
                    }
                }
            }
        }

        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn spawn_db_action(
    tx: &mpsc::UnboundedSender<DbResult>,
    action: app::Action,
    pool: Option<db::DbPool>,
) {
    let tx = tx.clone();
    tokio::spawn(async move {
        match action {
            app::Action::Connect(profile) => {
                let result = db::connect(&profile).await;
                let _ = tx.send(DbResult::Connected(result, profile));
            }
            app::Action::LoadSchema(show_system) => {
                if let Some(pool) = pool {
                    let result = db::load_schema(&pool, show_system).await;
                    let _ = tx.send(DbResult::SchemaLoaded(result));
                }
            }
            app::Action::RunQuery(sql) => {
                if let Some(pool) = pool {
                    let result = db::run_query(&pool, sql).await;
                    let _ = tx.send(DbResult::QueryOk(result));
                }
            }
            app::Action::SaveProfile(_) => {}
        }
    });
}
