use std::str::FromStr;

use sqlx::{FromRow, QueryBuilder, Sqlite, SqlitePool};

use crate::error::AppError;
use crate::tools::discovery_inbox::model::{
    DiscoveryItem, EnrichmentStatus, InboxCounts, ItemCategory, ItemStatus, ListInboxQuery,
};

#[derive(Debug, FromRow)]
struct DiscoveryRow {
    id: String,
    url: String,
    title: String,
    category: String,
    status: String,
    source_host: String,
    github_owner: Option<String>,
    github_repo: Option<String>,
    description: String,
    language: Option<String>,
    stars: Option<i64>,
    tags_json: String,
    notes: String,
    enrichment_status: String,
    created_at: String,
    updated_at: String,
}

impl TryFrom<DiscoveryRow> for DiscoveryItem {
    type Error = AppError;

    fn try_from(row: DiscoveryRow) -> Result<Self, Self::Error> {
        let category = ItemCategory::from_str(&row.category).map_err(AppError::Internal)?;
        let status = ItemStatus::from_str(&row.status).map_err(AppError::Internal)?;
        let enrichment_status =
            EnrichmentStatus::from_str(&row.enrichment_status).map_err(AppError::Internal)?;
        let tags: Vec<String> = serde_json::from_str(&row.tags_json)
            .map_err(|err| AppError::Internal(format!("invalid tags_json in db: {err}")))?;

        Ok(Self {
            id: row.id,
            url: row.url,
            title: row.title,
            category,
            status,
            source_host: row.source_host,
            github_owner: row.github_owner,
            github_repo: row.github_repo,
            description: row.description,
            language: row.language,
            stars: row.stars,
            tags,
            notes: row.notes,
            enrichment_status,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(Debug, FromRow)]
struct StatusCountRow {
    status: String,
    total: i64,
}

// Wrap each token in quotes with a prefix wildcard so punctuation like '-', '/', or ':' never breaks FTS5 syntax.
pub fn build_fts_query(raw: &str) -> Option<String> {
    let terms: Vec<String> = raw
        .split(|ch: char| ch.is_whitespace() || matches!(ch, '/' | ':' | '.' | '-' | '_'))
        .map(|part| part.replace('"', ""))
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .map(|part| format!("\"{part}\"*"))
        .collect();

    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

pub fn format_tags_storage(tags: &[String]) -> Result<(String, String), AppError> {
    let json = serde_json::to_string(tags)
        .map_err(|err| AppError::Internal(format!("failed to serialize tags: {err}")))?;
    let text = tags.join(" ");
    Ok((json, text))
}

pub async fn list_items(
    db: &SqlitePool,
    query: &ListInboxQuery,
) -> Result<Vec<DiscoveryItem>, AppError> {
    let mut qb = QueryBuilder::<Sqlite>::new(
        "SELECT id, url, title, category, status, source_host, github_owner, github_repo, \
         description, language, stars, tags_json, notes, enrichment_status, created_at, updated_at \
         FROM discovery_items WHERE 1=1",
    );

    if let Some(status) = query.status {
        qb.push(" AND status = ");
        qb.push_bind(status.as_str());
    }

    if let Some(category) = query.category {
        qb.push(" AND category = ");
        qb.push_bind(category.as_str());
    }

    if let Some(tag) = query
        .tag
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        let normalized = tag.to_ascii_lowercase();
        qb.push(" AND (' ' || LOWER(tags_text) || ' ') LIKE ");
        qb.push_bind(format!("% {normalized} %"));
    }

    if let Some(raw_q) = query.q.as_deref() {
        if let Some(fts_query) = build_fts_query(raw_q) {
            qb.push(
                " AND rowid IN (SELECT rowid FROM discovery_items_fts WHERE discovery_items_fts MATCH ",
            );
            qb.push_bind(fts_query);
            qb.push(")");
        }
    }

    qb.push(" ORDER BY created_at DESC");

    let rows: Vec<DiscoveryRow> = qb.build_query_as().fetch_all(db).await?;
    rows.into_iter().map(DiscoveryItem::try_from).collect()
}

pub async fn count_by_status(db: &SqlitePool) -> Result<InboxCounts, AppError> {
    let rows: Vec<StatusCountRow> =
        sqlx::query_as("SELECT status, COUNT(*) as total FROM discovery_items GROUP BY status")
            .fetch_all(db)
            .await?;

    let mut counts = InboxCounts::default();
    for row in rows {
        counts.all += row.total;
        match row.status.as_str() {
            "inbox" => counts.inbox = row.total,
            "trying" => counts.trying = row.total,
            "useful" => counts.useful = row.total,
            "archived" => counts.archived = row.total,
            _ => {}
        }
    }

    Ok(counts)
}

pub async fn count_total_items(db: &SqlitePool) -> Result<i64, AppError> {
    let (total,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM discovery_items")
        .fetch_one(db)
        .await?;
    Ok(total)
}

pub async fn get_by_id(db: &SqlitePool, id: &str) -> Result<DiscoveryItem, AppError> {
    let row: Option<DiscoveryRow> = sqlx::query_as(
        "SELECT id, url, title, category, status, source_host, github_owner, github_repo, \
         description, language, stars, tags_json, notes, enrichment_status, created_at, updated_at \
         FROM discovery_items WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;

    match row {
        Some(found) => DiscoveryItem::try_from(found),
        None => Err(AppError::NotFound(format!("Inbox item '{id}' not found."))),
    }
}

pub async fn insert_item(db: &SqlitePool, item: &DiscoveryItem) -> Result<(), AppError> {
    let (tags_json, tags_text) = format_tags_storage(&item.tags)?;

    let res = sqlx::query(
        "INSERT INTO discovery_items \
         (id, url, title, category, status, source_host, github_owner, github_repo, \
          description, language, stars, tags_json, tags_text, notes, enrichment_status, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&item.id)
    .bind(&item.url)
    .bind(&item.title)
    .bind(item.category.as_str())
    .bind(item.status.as_str())
    .bind(&item.source_host)
    .bind(&item.github_owner)
    .bind(&item.github_repo)
    .bind(&item.description)
    .bind(&item.language)
    .bind(item.stars)
    .bind(&tags_json)
    .bind(&tags_text)
    .bind(&item.notes)
    .bind(item.enrichment_status.as_str())
    .bind(&item.created_at)
    .bind(&item.updated_at)
    .execute(db)
    .await;

    match res {
        Ok(_) => Ok(()),
        Err(err) if is_unique_violation(&err) => Err(AppError::Conflict(
            "This URL is already saved in Discovery Inbox.".to_string(),
        )),
        Err(err) => Err(AppError::Database(err)),
    }
}

pub async fn update_item(db: &SqlitePool, item: &DiscoveryItem) -> Result<(), AppError> {
    let (tags_json, tags_text) = format_tags_storage(&item.tags)?;

    let res = sqlx::query(
        "UPDATE discovery_items \
         SET url = ?, title = ?, category = ?, status = ?, source_host = ?, github_owner = ?, github_repo = ?, \
             description = ?, language = ?, stars = ?, tags_json = ?, tags_text = ?, notes = ?, enrichment_status = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(&item.url)
    .bind(&item.title)
    .bind(item.category.as_str())
    .bind(item.status.as_str())
    .bind(&item.source_host)
    .bind(&item.github_owner)
    .bind(&item.github_repo)
    .bind(&item.description)
    .bind(&item.language)
    .bind(item.stars)
    .bind(&tags_json)
    .bind(&tags_text)
    .bind(&item.notes)
    .bind(item.enrichment_status.as_str())
    .bind(&item.updated_at)
    .bind(&item.id)
    .execute(db)
    .await;

    let res = match res {
        Ok(done) => done,
        Err(err) if is_unique_violation(&err) => {
            return Err(AppError::Conflict(
                "This URL is already saved in Discovery Inbox.".to_string(),
            ));
        }
        Err(err) => return Err(AppError::Database(err)),
    };

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "Inbox item '{}' not found.",
            item.id
        )));
    }

    Ok(())
}

pub async fn delete_item(db: &SqlitePool, id: &str) -> Result<(), AppError> {
    let res = sqlx::query("DELETE FROM discovery_items WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("Inbox item '{id}' not found.")));
    }

    Ok(())
}

fn is_unique_violation(err: &sqlx::Error) -> bool {
    if let Some(db_err) = err.as_database_error() {
        if db_err.code().as_deref() == Some("2067") {
            return true;
        }
        if db_err.message().contains("UNIQUE constraint failed") {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_query_sanitizes_punctuation_and_quotes() {
        assert_eq!(
            build_fts_query("tokio-rs/axum \"web\""),
            Some("\"tokio\"* \"rs\"* \"axum\"* \"web\"*".to_string())
        );
        assert_eq!(build_fts_query("   --- ///  "), None);
    }
}
