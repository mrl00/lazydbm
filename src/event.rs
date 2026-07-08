use color_eyre::Result;
use crossterm::event::{self, Event as CrosstermEvent, KeyEvent, MouseEvent};
use std::time::Duration;

/// Evento de alto nível que chega no `App::handle_event`.
/// Separar isso do `crossterm::event::Event` bruto facilita testar
/// a lógica de update sem precisar de um terminal de verdade.
#[derive(Debug, Clone)]
pub enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(u16, u16),
    /// disparado periodicamente mesmo sem input do usuário —
    /// útil pra animações, spinners de "carregando query", etc.
    Tick,
}

const TICK_RATE: Duration = Duration::from_millis(250);

/// Espera o próximo evento (ou o tick, o que vier primeiro).
pub fn next_event() -> Result<Event> {
    if event::poll(TICK_RATE)? {
        match event::read()? {
            CrosstermEvent::Key(key) => Ok(Event::Key(key)),
            CrosstermEvent::Mouse(mouse) => Ok(Event::Mouse(mouse)),
            CrosstermEvent::Resize(w, h) => Ok(Event::Resize(w, h)),
            _ => Ok(Event::Tick),
        }
    } else {
        Ok(Event::Tick)
    }
}
