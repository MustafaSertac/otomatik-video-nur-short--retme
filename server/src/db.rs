//! PostgreSQL bağlantı havuzu ve şema.
use std::sync::LazyLock;

use postgres::types::ToSql;
use postgres::{GenericClient, NoTls, Transaction};
use r2d2_postgres::PostgresConnectionManager;
use serde_json::Value;

use crate::error::Result;

pub type Conn = r2d2::PooledConnection<PostgresConnectionManager<NoTls>>;
pub type Params<'a> = &'a [&'a (dyn ToSql + Sync)];

pub const SCHEMA: &str = include_str!("schema.sql");

static POOL: LazyLock<r2d2::Pool<PostgresConnectionManager<NoTls>>> = LazyLock::new(|| {
    let manager = PostgresConnectionManager::new(crate::config::postgres(None), NoTls);
    r2d2::Pool::builder().max_size(24).min_idle(Some(2)).connection_timeout(std::time::Duration::from_secs(10)).build_unchecked(manager)
});

pub fn conn() -> Result<Conn> {
    Ok(POOL.get()?)
}

/// Satırları JSON nesnesi olarak verir. Panelin beklediği alan adları doğrudan sorgudan gelir.
pub fn rows(client: &mut impl GenericClient, sql: &str, params: Params) -> Result<Vec<Value>> {
    let found = client.query(&format!("SELECT row_to_json(t)::text FROM ({sql}) t"), params)?;
    found.iter().map(|row| Ok(serde_json::from_str(row.get(0))?)).collect()
}

pub fn row(client: &mut impl GenericClient, sql: &str, params: Params) -> Result<Option<Value>> {
    Ok(rows(client, sql, params)?.into_iter().next())
}

pub fn list(sql: &str, params: Params) -> Result<Vec<Value>> {
    rows(&mut *conn()?, sql, params)
}

pub fn one(sql: &str, params: Params) -> Result<Option<Value>> {
    Ok(list(sql, params)?.into_iter().next())
}

pub fn execute(sql: &str, params: Params) -> Result<u64> {
    Ok(conn()?.execute(sql, params)?)
}

/// Tek yazar: aynı anda iki işlem birbirinin sayaç ve kuyruk kararını bozmaz.
pub fn write<T>(work: impl FnOnce(&mut Transaction) -> Result<T>) -> Result<T> {
    let mut conn = conn()?;
    let mut tx = conn.transaction()?;
    tx.execute("SELECT pg_advisory_xact_lock(7201)", &[])?;
    let out = work(&mut tx)?;
    tx.commit()?;
    Ok(out)
}

/// COPY metin biçimi için bir alanı kaçışlar.
pub fn field(out: &mut String, value: Option<&str>) {
    let Some(value) = value else { return out.push_str("\\N") };
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\0' => {}
            _ => out.push(ch),
        }
    }
}

pub fn init() -> Result<()> {
    crate::config::prepare()?;
    write(|tx| Ok(tx.batch_execute(SCHEMA)?))
}
