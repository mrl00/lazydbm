# lazydbm

Gerenciador de banco de dados TUI (Terminal User Interface) desenvolvido em Rust.

![Rust](https://img.shields.io/badge/Rust-2024-orange)
![License](https://img.shields.io/badge/license-MIT-blue)

## Funcionalidades

- **Árvore de Schema** — Visualiza schemas e tabelas com navegação por teclado
- **Detalhes** — Painel com informações das colunas (tipo, PK, FK, default, nullability)
- **Editor SQL** — Editor de texto com cursor, seleção e scroll (via `tui-textarea`)
- **Tabela de Resultados** — Exibe queries com navegação por linha
- **Multi-banco** — Suporta PostgreSQL, MySQL e SQLite com pools nativos
- **Perfis de Conexão** — Persiste conexões em TOML (`~/.config/lazydbm/config.toml`)
- **Formulário de Conexão** — Cria novas conexões diretamente no app
- **Schemas de Sistema** — Toggle para mostrar/ocultar schemas internos do banco

## Layout

```
┌─ Schema ──────────┐┌─ SQL Editor ──────────────┐
│ ▸ app (6 tabelas)  ││                            │
│   usuarios         ││ SELECT * FROM usuarios;    │
│   produtos         ││                            │
│ ▸ audit (1 tabelas)│├─ Resultados ──────────────┤
├─ Detalhes ─────────┤│ id │ nome    │ email       │
│ Tabela: app.usuarios││ 1  │ Ana    │ ana@...     │
│ Colunas: 8         ││ 2  │ Bruno  │ bruno@...   │
│  id integer [PK]   ││                            │
│  nome varchar      ││                            │
└────────────────────┘└────────────────────────────┘
```

## Instalação

```bash
git clone https://github.com/seu-usuario/lazydbm.git
cd lazydbm

# Compilar (debug)
cargo build

# Compilar (release, otimizado)
cargo build --release
```

## Uso

```bash
cargo run

# Ou o binário compilado
./target/release/lazydbm
```

### Atalhos de Teclado

#### Geral

| Tecla | Ação |
|-------|------|
| `Ctrl+C` | Sai do programa (em qualquer lugar) |
| `q` | Sai do programa (fora do editor SQL) |
| `Tab` | Próximo painel |
| `Shift+Tab` | Painel anterior |

#### Tela de Conexão

| Tecla | Ação |
|-------|------|
| `↑` / `↓` | Navega na lista de perfis |
| `Enter` | Conecta ao perfil selecionado |
| `n` | Abre formulário para nova conexão |
| `Tab` | Alterna campos no formulário |
| `Esc` | Cancela formulário / volta pra lista |

#### Painel Schema

| Tecla | Ação |
|-------|------|
| `↑` / `↓` | Navega entre schemas e tabelas |
| `Enter` | Expande/recolhe schema |
| `H` | Mostra todos os schemas (incluindo de sistema) |
| `L` | Recolhe todos os schemas |

#### Editor SQL

| Tecla | Ação |
|-------|------|
| `Ctrl+Enter` | Executa a query SQL |
| `Esc` | Volta foco ao schema |
| Qualquer outra | Edita o texto normalmente |

## Configuração

Os perfis de conexão são salvos automaticamente em:

```
~/.config/lazydbm/config.toml
```

Exemplo de formato:

```toml
[[connections]]
name = "Produção"
url = "postgres://user:senha@localhost:5432/minha_db"
database = "minha_db"

[[connections]]
name = "SQLite Local"
url = "sqlite://./dados.db"
database = "dados.db"
```

## Estrutura do Projeto

```
src/
├── main.rs              # Ponto de entrada, setup do terminal, event loop
├── app.rs               # Estado da aplicação + lógica de eventos
├── event.rs             # Abstração de eventos do terminal
├── db/
│   ├── mod.rs           # DbPool enum, schema tree, queries
│   └── profiles.rs      # Persistência de perfis de conexão (TOML)
└── ui/
    ├── mod.rs           # Layout principal + status bar
    ├── tree.rs          # Árvore de schema (painel superior esquerdo)
    ├── details.rs       # Detalhes do item selecionado (painel inferior esquerdo)
    ├── editor.rs        # Editor SQL (painel superior direito)
    ├── results.rs       # Tabela de resultados (painel inferior direito)
    └── connection_picker.rs # Tela de seleção de conexão
```

## Dependências

| Crate | Função |
|-------|--------|
| `ratatui` | Framework TUI |
| `crossterm` | Backend de terminal |
| `tui-textarea` | Widget de editor de texto |
| `tokio` | Runtime async |
| `sqlx` | Drivers nativos (Postgres/SQLite/MySQL) |
| `color-eyre` | Tratamento de erros |
| `serde` + `toml` | Serialização TOML |
| `dirs` | Diretórios de configuração do sistema |

## Roadmap

- [ ] Autocomplete de colunas/tabelas no editor
- [ ] Exportar resultados (CSV/JSON)
- [ ] Tratamento de tipos no `run_query` (atualmente tudo vira String)
- [ ] PK/FK para MySQL e SQLite
- [ ] Senhas encriptadas nos perfis
- [ ] Delete de perfis de conexão

## Licença

MIT
