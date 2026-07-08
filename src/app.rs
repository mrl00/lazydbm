use crate::db::{ConnectionProfile, DbPool, QueryResult, SchemaTree};
use crate::event::Event;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tui_textarea::TextArea;

/// Modo atual da aplicação. Controla se estamos na tela de seleção
/// de conexão ou no painel principal com schema/editor/resultados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    /// Tela inicial — bloqueia até o usuário escolher ou criar uma conexão
    ConnectionPicker,
    /// Painéis principais (schema, editor, resultados)
    Main,
}

/// Estado específico do formulário de nova conexão.
/// Cada campo é uma String simples — por enquanto sem tui-textarea.
#[derive(Debug, Clone, Default)]
pub struct NewConnectionForm {
    pub name: String,
    pub url: String,
    pub database: String,
    /// Qual campo está focado: 0=name, 1=url, 2=database
    pub focused_field: usize,
}

impl NewConnectionForm {
    /// Alterna o foco entre os campos (circular)
    fn next_field(&mut self) {
        self.focused_field = (self.focused_field + 1) % 3;
    }

    /// Limpa todos os campos
    fn clear(&mut self) {
        self.name.clear();
        self.url.clear();
        self.database.clear();
        self.focused_field = 0;
    }

    /// Insere um caractere no campo focado
    fn push_char(&mut self, c: char) {
        match self.focused_field {
            0 => self.name.push(c),
            1 => self.url.push(c),
            2 => self.database.push(c),
            _ => {}
        }
    }

    /// Remove último caractere do campo focado
    fn pop_char(&mut self) {
        match self.focused_field {
            0 => { self.name.pop(); }
            1 => { self.url.pop(); }
            2 => { self.database.pop(); }
            _ => {}
        }
    }

    /// Converte o formulário em ConnectionProfile
    fn to_profile(&self) -> ConnectionProfile {
        ConnectionProfile {
            name: self.name.clone(),
            url: self.url.clone(),
            database: self.database.clone(),
        }
    }

    /// Verifica se o formulário está preenchido o suficiente para conectar
    fn is_valid(&self) -> bool {
        !self.name.is_empty() && !self.url.is_empty() && !self.database.is_empty()
    }
}

/// Estado da tela de seleção de conexão.
/// Inclui a lista de perfis salvos e o formulário de nova conexão.
#[derive(Debug, Clone)]
pub struct ConnectionPickerState {
    pub profiles: Vec<ConnectionProfile>,
    pub selected: usize,
    /// Se estamos no modo de formulário (n pressionado)
    pub form_mode: bool,
    pub form: NewConnectionForm,
}

impl ConnectionPickerState {
    pub fn select_next(&mut self) {
        if !self.profiles.is_empty() {
            self.selected = (self.selected + 1) % self.profiles.len();
        }
    }

    pub fn select_prev(&mut self) {
        if !self.profiles.is_empty() {
            self.selected = (self.selected + self.profiles.len() - 1) % self.profiles.len();
        }
    }
}

/// Qual painel está com o foco no momento. Todo evento de teclado
/// que não for um atalho global (quit, trocar de painel) é roteado
/// pro painel focado. Só é relevante quando mode == Main.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    SchemaTree,
    SqlEditor,
    ResultsTable,
}

impl Focus {
    fn next(self) -> Self {
        match self {
            Focus::SchemaTree => Focus::SqlEditor,
            Focus::SqlEditor => Focus::ResultsTable,
            Focus::ResultsTable => Focus::SchemaTree,
        }
    }

    fn prev(self) -> Self {
        match self {
            Focus::SchemaTree => Focus::ResultsTable,
            Focus::SqlEditor => Focus::SchemaTree,
            Focus::ResultsTable => Focus::SqlEditor,
        }
    }
}

/// Ações que exigem trabalho assíncrono (I/O de rede/banco).
/// `handle_event` é síncrono e só produz uma `Action`; quem
/// efetivamente `.await`s é o `dispatch`, no loop principal.
pub enum Action {
    Connect(ConnectionProfile),
    LoadSchema(bool), // show_system
    RunQuery(String),
    SaveProfile(ConnectionProfile),
}

/// Resultado de operações async que são comunicadas de volta via canal.
pub enum DbResult {
    Connected(Result<DbPool, color_eyre::eyre::Report>, ConnectionProfile),
    SchemaLoaded(Result<SchemaTree, color_eyre::eyre::Report>),
    QueryOk(Result<QueryResult, color_eyre::eyre::Report>),
}

pub struct App {
    /// Modo atual da aplicação
    pub mode: AppMode,

    /// Foco dos painéis (só relevante quando mode == Main)
    pub focus: Focus,
    pub should_quit: bool,

    // estado de conexão
    pub pool: Option<DbPool>,

    // estado da tela de seleção de conexão
    pub picker: ConnectionPickerState,

    // painel esquerdo: árvore de schema
    pub schema: SchemaTree,

    // painel central: editor SQL (usa tui-textarea para cursor, seleção e scroll)
    pub sql_editor: TextArea<'static>,

    // painel inferior: resultado da última query
    pub last_result: Option<QueryResult>,
    pub status_message: Option<String>,
}

impl App {
    pub fn new() -> Self {
        // Configura o TextArea com estilo básico para edição SQL
        let mut sql_editor = TextArea::default();
        sql_editor.set_block(
            ratatui::widgets::Block::default()
                .title(" SQL (Ctrl+Enter roda) ")
                .borders(ratatui::widgets::Borders::ALL),
        );

        // Carrega perfis de conexão salvos
        let profiles = crate::db::load_profiles().unwrap_or_default();

        Self {
            mode: AppMode::ConnectionPicker,
            focus: Focus::SchemaTree,
            should_quit: false,
            pool: None,
            picker: ConnectionPickerState {
                profiles,
                selected: 0,
                form_mode: false,
                form: NewConnectionForm::default(),
            },
            schema: SchemaTree::default(),
            sql_editor,
            last_result: None,
            status_message: Some("Selecione uma conexão ou pressione 'n' para criar nova.".into()),
        }
    }

    /// Traduz um evento bruto em, no máximo, uma `Action` a ser processada.
    /// O roteamento depende do modo atual: ConnectionPicker ou Main.
    pub fn handle_event(&mut self, event: Event) -> Option<Action> {
        let Event::Key(key) = event else {
            return None;
        };

        // atalhos globais (funcionam em qualquer modo)
        match (key.code, key.modifiers) {
            (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                self.should_quit = true;
                return None;
            }
            _ => {}
        }

        // roteamento baseado no modo
        match self.mode {
            AppMode::ConnectionPicker => self.handle_connection_picker_key(key),
            AppMode::Main => self.handle_main_key(key),
        }
    }

    /// Atalhos globais e roteamento quando estamos no modo Main
    fn handle_main_key(&mut self, key: KeyEvent) -> Option<Action> {
        // atalhos globais do modo Main
        match (key.code, key.modifiers) {
            (KeyCode::Char('q'), KeyModifiers::NONE) if self.focus != Focus::SqlEditor => {
                self.should_quit = true;
                return None;
            }
            (KeyCode::Tab, _) => {
                self.focus = self.focus.next();
                return None;
            }
            (KeyCode::BackTab, _) => {
                self.focus = self.focus.prev();
                return None;
            }
            _ => {}
        }

        // delega pro painel ativo
        match self.focus {
            Focus::SchemaTree => self.handle_tree_key(key),
            Focus::SqlEditor => self.handle_editor_key(key),
            Focus::ResultsTable => self.handle_results_key(key.code),
        }
    }

    /// Trata eventos na tela de seleção de conexão.
    /// Dois modos: lista de perfis ou formulário de nova conexão.
    fn handle_connection_picker_key(&mut self, key: KeyEvent) -> Option<Action> {
        // Se estamos no modo formulário, delega pro handler de formulário
        if self.picker.form_mode {
            return self.handle_form_key(key);
        }

        // Modo lista de perfis
        match key.code {
            KeyCode::Down => {
                self.picker.select_next();
                None
            }
            KeyCode::Up => {
                self.picker.select_prev();
                None
            }
            KeyCode::Enter => {
                if let Some(profile) = self.picker.profiles.get(self.picker.selected) {
                    Some(Action::Connect(profile.clone()))
                } else {
                    None
                }
            }
            // 'n' entra no modo de formulário
            KeyCode::Char('n') => {
                self.picker.form_mode = true;
                self.picker.form.clear();
                self.status_message = Some("Preencha os campos e pressione Enter para conectar.".into());
                None
            }
            // 'q' sai do programa (exceto no formulário)
            KeyCode::Char('q') => {
                self.should_quit = true;
                None
            }
            _ => None,
        }
    }

    /// Trata eventos no formulário de nova conexão.
    /// Tab alterna campo, Enter confirma, Esc cancela.
    fn handle_form_key(&mut self, key: KeyEvent) -> Option<Action> {
        match (key.code, key.modifiers) {
            // Tab alterna entre os campos
            (KeyCode::Tab, _) => {
                self.picker.form.next_field();
                None
            }
            // Enter confirma o formulário
            (KeyCode::Enter, _) => {
                if self.picker.form.is_valid() {
                    let profile = self.picker.form.to_profile();
                    self.picker.form_mode = false;
                    Some(Action::Connect(profile))
                } else {
                    self.status_message = Some("Preencha todos os campos.".into());
                    None
                }
            }
            // Esc cancela e volta pra lista
            (KeyCode::Esc, _) => {
                self.picker.form_mode = false;
                self.status_message = Some("Selecione uma conexão ou pressione 'n' para criar nova.".into());
                None
            }
            // Backspace remove último caractere do campo focado
            (KeyCode::Backspace, _) => {
                self.picker.form.pop_char();
                None
            }
            // Qualquer outro caractere é inserido no campo focado
            (KeyCode::Char(c), _) => {
                self.picker.form.push_char(c);
                None
            }
            _ => None,
        }
    }

    fn handle_tree_key(&mut self, key: KeyEvent) -> Option<Action> {
        match (key.code, key.modifiers) {
            (KeyCode::Down, _) => {
                self.schema.select_next();
                None
            }
            (KeyCode::Up, _) => {
                self.schema.select_prev();
                None
            }
            (KeyCode::Enter, _) => {
                self.schema.toggle_expand();
                None
            }
            (KeyCode::Char('H'), _) => {
                self.schema.show_system = !self.schema.show_system;
                Some(Action::LoadSchema(self.schema.show_system))
            }
            (KeyCode::Char('L'), _) => {
                self.schema.collapse_all();
                None
            }
            _ => None,
        }
    }

    fn handle_editor_key(&mut self, key: KeyEvent) -> Option<Action> {
        match (key.code, key.modifiers) {
            // Ctrl+Enter executa a query atual
            (KeyCode::Enter, KeyModifiers::CONTROL) => {
                Some(Action::RunQuery(self.sql_editor.lines().join("\n")))
            }
            // Esc volta o foco à árvore de schema
            (KeyCode::Esc, _) => {
                self.focus = Focus::SchemaTree;
                None
            }
            // Qualquer outra tecla é delegada ao TextArea
            _ => {
                self.sql_editor.input(key);
                None
            }
        }
    }

    fn handle_results_key(&mut self, code: KeyCode) -> Option<Action> {
        match code {
            KeyCode::Down => {
                if let Some(result) = &mut self.last_result {
                    result.select_next_row();
                }
                None
            }
            KeyCode::Up => {
                if let Some(result) = &mut self.last_result {
                    result.select_prev_row();
                }
                None
            }
            _ => None,
        }
    }

    /// Processa uma `Action` de forma síncrona. Operações async
    /// (Connect, LoadSchema, RunQuery) retornam a Action pra ser
    /// spawnada pelo caller, evitando bloquear o event loop.
    pub fn dispatch(&mut self, action: Action) -> Option<Action> {
        match action {
            Action::Connect(profile) => {
                self.status_message = Some(format!("Conectando a {}...", profile.database));
                Some(Action::Connect(profile))
            }
            Action::LoadSchema(show_system) => {
                self.status_message = Some("Carregando schema...".into());
                Some(Action::LoadSchema(show_system))
            }
            Action::RunQuery(sql) => {
                self.status_message = Some("Executando query...".into());
                Some(Action::RunQuery(sql))
            }
            Action::SaveProfile(profile) => {
                if let Err(e) = crate::db::save_profile(&profile) {
                    self.status_message = Some(format!("Erro ao salvar perfil: {e}"));
                }
                None
            }
        }
    }

    /// Aplica o resultado de uma operação async no estado da aplicação.
    /// Retorna uma `Action` pra ser spawnada (ex: carregar schema após conexão).
    pub fn apply_result(&mut self, result: DbResult) -> Option<Action> {
        match result {
            DbResult::Connected(Ok(pool), profile) => {
                self.pool = Some(pool);
                self.status_message = Some(format!("Conectado a {}", profile.database));
                self.mode = AppMode::Main;
                self.focus = Focus::SchemaTree;
                Some(Action::SaveProfile(profile))
            }
            DbResult::Connected(Err(e), _) => {
                self.status_message = Some(format!("Erro ao conectar: {e}"));
                None
            }
            DbResult::SchemaLoaded(Ok(tree)) => {
                self.schema = tree;
                self.status_message = Some("Schema carregado.".into());
                None
            }
            DbResult::SchemaLoaded(Err(e)) => {
                self.status_message = Some(format!("Erro ao ler schema: {e}"));
                None
            }
            DbResult::QueryOk(Ok(result)) => {
                self.status_message =
                    Some(format!("{} linha(s) retornada(s)", result.row_count()));
                self.last_result = Some(result);
                self.focus = Focus::ResultsTable;
                None
            }
            DbResult::QueryOk(Err(e)) => {
                self.status_message = Some(format!("Erro na query: {e}"));
                None
            }
        }
    }
}
