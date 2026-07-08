use color_eyre::eyre::Result;
use sqlx::{Column, Row};

pub mod profiles;
pub use profiles::{load_profiles, save_profile, ConnectionProfile};

// ---------------------------------------------------------------------
// DbPool — enum com o pool nativo de cada driver
// ---------------------------------------------------------------------

#[derive(Clone)]
pub enum DbPool {
    Postgres(sqlx::PgPool),
    MySql(sqlx::MySqlPool),
    SQLite(sqlx::SqlitePool),
}

pub async fn connect(profile: &ConnectionProfile) -> Result<DbPool> {
    let url = &profile.url;
    let pool = if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        DbPool::Postgres(sqlx::PgPool::connect(url).await?)
    } else if url.starts_with("mysql://") {
        DbPool::MySql(sqlx::MySqlPool::connect(url).await?)
    } else if url.starts_with("sqlite://") {
        DbPool::SQLite(sqlx::SqlitePool::connect(url).await?)
    } else {
        color_eyre::eyre::bail!("URL não suportada: prefixo desconhecido (use postgres://, mysql:// ou sqlite://)");
    };
    Ok(pool)
}

// ---------------------------------------------------------------------
// Schema tree (schemas → tabelas → colunas)
// ---------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub is_pk: bool,
    pub fk_references: Option<String>, // "schema.table.column"
    pub default: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TableNode {
    pub name: String,
    pub columns: Vec<ColumnInfo>,
}

#[derive(Debug, Clone)]
pub struct SchemaNode {
    pub name: String,
    pub tables: Vec<TableNode>,
    pub expanded: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SchemaTree {
    pub schemas: Vec<SchemaNode>,
    /// Índice no item visível atualmente selecionado
    pub selected: usize,
    /// Mostrar schemas de sistema (pg_catalog, information_schema, etc.)
    pub show_system: bool,
}

impl SchemaTree {
    /// Conta itens visíveis na árvore (schemas sempre visíveis,
    /// tabelas aparecem quando o schema está expandido).
    pub fn visible_count(&self) -> usize {
        let mut count = 0;
        for schema in &self.schemas {
            count += 1;
            if schema.expanded {
                count += schema.tables.len();
            }
        }
        count
    }

    /// Retorna informações sobre o item selecionado para o painel de detalhes.
    pub fn selected_info(&self) -> Option<SelectedInfo<'_>> {
        let mut idx = 0;
        for schema in &self.schemas {
            if idx == self.selected {
                return Some(SelectedInfo::Schema {
                    name: &schema.name,
                    tables: &schema.tables,
                });
            }
            idx += 1;
            if schema.expanded {
                for table in &schema.tables {
                    if idx == self.selected {
                        return Some(SelectedInfo::Table {
                            schema: &schema.name,
                            name: &table.name,
                            columns: &table.columns,
                        });
                    }
                    idx += 1;
                }
            }
        }
        None
    }

    pub fn select_next(&mut self) {
        let len = self.visible_count();
        if len > 0 {
            self.selected = (self.selected + 1) % len;
        }
    }

    pub fn select_prev(&mut self) {
        let len = self.visible_count();
        if len > 0 {
            self.selected = (self.selected + len - 1) % len;
        }
    }

    /// Shift+L: recolher todos os schemas.
    pub fn collapse_all(&mut self) {
        for schema in &mut self.schemas {
            schema.expanded = false;
        }
    }

    /// Enter: alterna expansão do schema.
    pub fn toggle_expand(&mut self) {
        let mut idx = 0;
        for si in 0..self.schemas.len() {
            if idx == self.selected {
                self.schemas[si].expanded = !self.schemas[si].expanded;
                self.clamp_selection();
                return;
            }
            idx += 1;
            if self.schemas[si].expanded {
                idx += self.schemas[si].tables.len();
            }
        }
    }

    fn clamp_selection(&mut self) {
        let len = self.visible_count();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }
}

// ---------------------------------------------------------------------
// Schema loading
// ---------------------------------------------------------------------

#[derive(Debug)]
pub enum SelectedInfo<'a> {
    Schema {
        name: &'a str,
        tables: &'a [TableNode],
    },
    Table {
        schema: &'a str,
        name: &'a str,
        columns: &'a [ColumnInfo],
    },
}

pub async fn load_schema(pool: &DbPool, show_system: bool) -> Result<SchemaTree> {
    match pool {
        DbPool::Postgres(p) => {
            // 1) Lista schemas
            let schema_rows: Vec<(String,)> = if show_system {
                sqlx::query_as(
                    "SELECT nspname::text FROM pg_namespace ORDER BY nspname",
                )
                .fetch_all(p)
                .await?
            } else {
                sqlx::query_as(
                    "SELECT nspname::text FROM pg_namespace
                     WHERE nspname NOT IN ('pg_catalog', 'information_schema', 'pg_toast')
                     ORDER BY nspname",
                )
                .fetch_all(p)
                .await?
            };

            let mut tree = SchemaTree::default();
            tree.show_system = show_system;
            for (name,) in schema_rows {
                tree.schemas.push(SchemaNode {
                    name,
                    tables: Vec::new(),
                    expanded: false,
                });
            }

            // 2) Carrega colunas com PK, FK e default
            let where_clause = if show_system {
                "true".to_string()
            } else {
                "c.table_schema NOT IN ('pg_catalog', 'information_schema')".to_string()
            };
            let col_sql = format!(
                "SELECT
                    c.table_schema::text,
                    c.table_name::text,
                    c.column_name::text,
                    c.data_type::text,
                    c.is_nullable::text,
                    c.column_default::text,
                    CASE WHEN pk.column_name IS NOT NULL THEN true ELSE false END AS is_pk,
                    fk.ref_table::text AS fk_ref_table,
                    fk.ref_column::text AS fk_ref_column,
                    fk.ref_schema::text AS fk_ref_schema
                 FROM information_schema.columns c
                 LEFT JOIN (
                     SELECT ku.table_schema, ku.table_name, ku.column_name
                     FROM information_schema.table_constraints tc
                     JOIN information_schema.key_column_usage ku
                       ON tc.constraint_name = ku.constraint_name
                       AND tc.table_schema = ku.table_schema
                     WHERE tc.constraint_type = 'PRIMARY KEY'
                 ) pk ON pk.table_schema = c.table_schema
                    AND pk.table_name = c.table_name
                    AND pk.column_name = c.column_name
                 LEFT JOIN (
                     SELECT
                         ku.table_schema, ku.table_name, ku.column_name,
                         ccu.table_schema AS ref_schema,
                         ccu.table_name AS ref_table,
                         ccu.column_name AS ref_column
                     FROM information_schema.table_constraints tc
                     JOIN information_schema.key_column_usage ku
                       ON tc.constraint_name = ku.constraint_name
                       AND tc.table_schema = ku.table_schema
                     JOIN information_schema.constraint_column_usage ccu
                       ON tc.constraint_name = ccu.constraint_name
                       AND tc.table_schema = ccu.table_schema
                     WHERE tc.constraint_type = 'FOREIGN KEY'
                 ) fk ON fk.table_schema = c.table_schema
                    AND fk.table_name = c.table_name
                    AND fk.column_name = c.column_name
                 WHERE {where_clause}
                 ORDER BY c.table_schema, c.table_name, c.ordinal_position"
            );
            let col_rows = sqlx::query(sqlx::AssertSqlSafe(col_sql))
                .fetch_all(p)
                .await?;

            for row in col_rows {
                let schema_name: String = row.try_get("table_schema")?;
                let table_name: String = row.try_get("table_name")?;

                let fk_ref: Option<String> = match (
                    row.try_get::<Option<String>, _>("fk_ref_schema")?,
                    row.try_get::<Option<String>, _>("fk_ref_table")?,
                    row.try_get::<Option<String>, _>("fk_ref_column")?,
                ) {
                    (Some(s), Some(t), Some(c)) => Some(format!("{s}.{t}.{c}")),
                    _ => None,
                };

                let column = ColumnInfo {
                    name: row.try_get("column_name")?,
                    data_type: row.try_get("data_type")?,
                    nullable: row.try_get::<String, _>("is_nullable")? == "YES",
                    is_pk: row.try_get::<bool, _>("is_pk")?,
                    fk_references: fk_ref,
                    default: row.try_get("column_default")?,
                };

                let si = match tree.schemas.iter().position(|s| s.name == schema_name) {
                    Some(i) => i,
                    None => {
                        tree.schemas.push(SchemaNode {
                            name: schema_name,
                            tables: Vec::new(),
                            expanded: false,
                        });
                        tree.schemas.len() - 1
                    }
                };

                let ti = match tree.schemas[si].tables.iter().position(|t| t.name == table_name) {
                    Some(i) => i,
                    None => {
                        tree.schemas[si].tables.push(TableNode {
                            name: table_name,
                            columns: Vec::new(),
                        });
                        tree.schemas[si].tables.len() - 1
                    }
                };

                tree.schemas[si].tables[ti].columns.push(column);
            }
            Ok(tree)
        }
        DbPool::MySql(p) => {
            let rows = sqlx::query(
                "SELECT table_schema, table_name, column_name, data_type, is_nullable
                 FROM information_schema.columns
                 WHERE table_schema NOT IN ('mysql', 'information_schema', 'performance_schema', 'sys')
                 ORDER BY table_schema, table_name, ordinal_position",
            )
            .fetch_all(p)
            .await?;

            let mut tree = SchemaTree::default();
            for row in rows {
                let schema_name: String = row.try_get("table_schema")?;
                let table_name: String = row.try_get("table_name")?;
                let column = ColumnInfo {
                    name: row.try_get("column_name")?,
                    data_type: row.try_get("data_type")?,
                    nullable: row.try_get::<String, _>("is_nullable")? == "YES",
                    is_pk: false,
                    fk_references: None,
                    default: None,
                };

                let si = match tree.schemas.iter().position(|s| s.name == schema_name) {
                    Some(i) => i,
                    None => {
                        tree.schemas.push(SchemaNode {
                            name: schema_name,
                            tables: Vec::new(),
                            expanded: false,
                        });
                        tree.schemas.len() - 1
                    }
                };

                let ti = match tree.schemas[si].tables.iter().position(|t| t.name == table_name) {
                    Some(i) => i,
                    None => {
                        tree.schemas[si].tables.push(TableNode {
                            name: table_name,
                            columns: Vec::new(),
                        });
                        tree.schemas[si].tables.len() - 1
                    }
                };

                tree.schemas[si].tables[ti].columns.push(column);
            }
            Ok(tree)
        }
        DbPool::SQLite(p) => {
            let tables: Vec<(String,)> = sqlx::query_as(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )
            .fetch_all(p)
            .await?;

            let mut tree = SchemaTree::default();
            tree.schemas.push(SchemaNode {
                name: "main".into(),
                tables: Vec::new(),
                expanded: true,
            });

            for (table_name,) in &tables {
                let cols: Vec<(String, String, bool)> = sqlx::query_as(
                    "SELECT name, type, \"notnull\" = 0 AS nullable FROM pragma_table_info(?1)",
                )
                .bind(table_name)
                .fetch_all(p)
                .await?;

                tree.schemas[0].tables.push(TableNode {
                    name: table_name.clone(),
                    columns: cols
                        .into_iter()
                        .map(|(name, data_type, nullable)| ColumnInfo {
                            name,
                            data_type,
                            nullable,
                            is_pk: false,
                            fk_references: None,
                            default: None,
                        })
                        .collect(),
                });
            }
            Ok(tree)
        }
    }
}

// ---------------------------------------------------------------------
// Execução de queries
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct QueryResult {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub selected_row: usize,
}

impl QueryResult {
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn select_next_row(&mut self) {
        if !self.rows.is_empty() {
            self.selected_row = (self.selected_row + 1) % self.rows.len();
        }
    }

    pub fn select_prev_row(&mut self) {
        if !self.rows.is_empty() {
            self.selected_row = (self.selected_row + self.rows.len() - 1) % self.rows.len();
        }
    }
}

pub async fn run_query(pool: &DbPool, sql: String) -> Result<QueryResult> {
    macro_rules! exec {
        ($p:expr) => {{
            let rows: Vec<_> = sqlx::query(sqlx::AssertSqlSafe(sql))
                .fetch_all($p)
                .await
                .map_err(|e| color_eyre::eyre::eyre!("SQL error: {e}"))?;

            let headers = rows
                .first()
                .map(|r| r.columns().iter().map(|c| c.name().to_string()).collect())
                .unwrap_or_default();

            let data = rows
                .iter()
                .map(|row| {
                    (0..row.columns().len())
                        .map(|i| {
                            row.try_get::<String, _>(i)
                                .unwrap_or_else(|_| "<binário/não-texto>".to_string())
                        })
                        .collect()
                })
                .collect();

            Ok(QueryResult {
                headers,
                rows: data,
                selected_row: 0,
            })
        }};
    }
    match pool {
        DbPool::Postgres(p) => exec!(p),
        DbPool::MySql(p) => exec!(p),
        DbPool::SQLite(p) => exec!(p),
    }
}
