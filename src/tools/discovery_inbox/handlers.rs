use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use url::Url;
use uuid::Uuid;

use crate::error::AppError;
use crate::state::AppState;
use crate::tools::discovery_inbox::github::{fetch_repo_metadata, parse_github_url, GitHubTarget};
use crate::tools::discovery_inbox::model::{
    CreateItemRequest, DiscoveryItem, EnrichmentStatus, InboxListResponse, ItemCategory,
    ItemStatus, ListInboxQuery, UpdateItemRequest,
};
use crate::tools::discovery_inbox::repo;

const MAX_TAGS: usize = 20;

pub async fn list_inbox(
    State(state): State<AppState>,
    Query(query): Query<ListInboxQuery>,
) -> Result<Json<InboxListResponse>, AppError> {
    let (items, counts) = tokio::try_join!(
        repo::list_items(&state.db, &query),
        repo::count_by_status(&state.db)
    )?;

    Ok(Json(InboxListResponse { items, counts }))
}

pub async fn create_item(
    State(state): State<AppState>,
    Json(payload): Json<CreateItemRequest>,
) -> Result<(StatusCode, Json<DiscoveryItem>), AppError> {
    let parsed_url = validate_and_normalize_url(&payload.url)?;
    let normalized_url = canonical_url_string(&parsed_url);
    let source_host = parsed_url
        .host_str()
        .ok_or_else(|| AppError::Validation("URL must contain a valid host.".to_string()))?
        .to_ascii_lowercase();

    let github_target = parse_github_url(&parsed_url);
    let category = payload
        .category
        .unwrap_or_else(|| infer_category(&source_host, github_target.as_ref()));

    let mut tags = normalize_tags(payload.tags.unwrap_or_default());
    let notes = payload.notes.unwrap_or_default().trim().to_string();

    let custom_title = payload
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string);

    let mut title = custom_title
        .clone()
        .unwrap_or_else(|| default_title(&parsed_url, github_target.as_ref(), &source_host));
    let mut description = String::new();
    let mut language = None;
    let mut stars = None;
    let mut enrichment_status = EnrichmentStatus::None;

    let auto_enrich = payload.auto_enrich.unwrap_or(true);
    if auto_enrich {
        if let Some(target) = github_target.as_ref() {
            match fetch_repo_metadata(&state.http, &target.owner, &target.repo).await {
                Ok(meta) => {
                    if custom_title.is_none() {
                        title = meta.full_name;
                    }
                    description = meta.description;
                    language = meta.language;
                    stars = Some(meta.stars);
                    tags = merge_tags(tags, meta.topics);
                    enrichment_status = EnrichmentStatus::Ok;
                }
                Err(err) => {
                    tracing::warn!(
                        owner = %target.owner,
                        repo = %target.repo,
                        error = %err,
                        "GitHub metadata enrichment failed; saving item without enrichment"
                    );
                    enrichment_status = EnrichmentStatus::Failed;
                }
            }
        }
    }

    let now = Utc::now().to_rfc3339();
    let item = DiscoveryItem {
        id: Uuid::new_v4().to_string(),
        url: normalized_url,
        title,
        category,
        status: ItemStatus::Inbox,
        source_host,
        github_owner: github_target.as_ref().map(|t| t.owner.clone()),
        github_repo: github_target.as_ref().map(|t| t.repo.clone()),
        description,
        language,
        stars,
        tags,
        notes,
        enrichment_status,
        created_at: now.clone(),
        updated_at: now,
    };

    repo::insert_item(&state.db, &item).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

pub async fn update_inbox_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateItemRequest>,
) -> Result<Json<DiscoveryItem>, AppError> {
    let mut item = repo::get_by_id(&state.db, &id).await?;

    if let Some(title) = payload.title {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Title cannot be empty.".to_string()));
        }
        item.title = trimmed.to_string();
    }

    if let Some(category) = payload.category {
        item.category = category;
    }

    if let Some(status) = payload.status {
        item.status = status;
    }

    if let Some(tags) = payload.tags {
        item.tags = normalize_tags(tags);
    }

    if let Some(notes) = payload.notes {
        item.notes = notes.trim().to_string();
    }

    item.updated_at = Utc::now().to_rfc3339();
    repo::update_item(&state.db, &item).await?;

    Ok(Json(item))
}

pub async fn refresh_enrichment(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<DiscoveryItem>, AppError> {
    let mut item = repo::get_by_id(&state.db, &id).await?;

    let (owner, repo_name) = match (item.github_owner.as_deref(), item.github_repo.as_deref()) {
        (Some(owner), Some(repo_name)) => (owner.to_string(), repo_name.to_string()),
        _ => {
            return Err(AppError::Validation(
                "Metadata refresh is only supported for GitHub URLs.".to_string(),
            ));
        }
    };

    let meta = fetch_repo_metadata(&state.http, &owner, &repo_name).await?;
    item.description = meta.description;
    item.language = meta.language;
    item.stars = Some(meta.stars);
    item.tags = merge_tags(std::mem::take(&mut item.tags), meta.topics);
    item.enrichment_status = EnrichmentStatus::Ok;
    item.updated_at = Utc::now().to_rfc3339();

    repo::update_item(&state.db, &item).await?;
    Ok(Json(item))
}

pub async fn delete_inbox_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    repo::delete_item(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn validate_and_normalize_url(raw: &str) -> Result<Url, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("URL is required.".to_string()));
    }

    let parsed = Url::parse(trimmed)
        .map_err(|_| AppError::Validation("Please enter a valid http or https URL.".to_string()))?;

    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(AppError::Validation(
            "Only http and https URLs are allowed.".to_string(),
        ));
    }

    if parsed.host_str().is_none() {
        return Err(AppError::Validation(
            "URL must include a valid host.".to_string(),
        ));
    }

    Ok(parsed)
}

fn canonical_url_string(url: &Url) -> String {
    let raw = url.as_str();
    if url.query().is_none() && url.fragment().is_none() && raw.ends_with('/') {
        raw.trim_end_matches('/').to_string()
    } else {
        raw.to_string()
    }
}

fn infer_category(source_host: &str, github: Option<&GitHubTarget>) -> ItemCategory {
    if let Some(target) = github {
        return if target.looks_like_skill {
            ItemCategory::Skill
        } else {
            ItemCategory::Repo
        };
    }

    if source_host.contains("instagram.com")
        || source_host.contains("tiktok.com")
        || source_host.contains("youtube.com")
        || source_host == "youtu.be"
    {
        return ItemCategory::Video;
    }

    ItemCategory::Article
}

fn default_title(url: &Url, github: Option<&GitHubTarget>, source_host: &str) -> String {
    if let Some(target) = github {
        return format!("{}/{}", target.owner, target.repo);
    }

    let path = url.path().trim_matches('/');
    if path.is_empty() {
        source_host.to_string()
    } else {
        format!("{source_host}/{path}")
    }
}

fn normalize_tags(raw_tags: Vec<String>) -> Vec<String> {
    let mut cleaned = Vec::new();
    for tag in raw_tags {
        let normalized: String = tag
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .collect();
        if !normalized.is_empty() && !cleaned.contains(&normalized) {
            cleaned.push(normalized);
            if cleaned.len() >= MAX_TAGS {
                break;
            }
        }
    }
    cleaned
}

fn merge_tags(existing: Vec<String>, extra: Vec<String>) -> Vec<String> {
    let mut combined = existing;
    combined.extend(extra);
    normalize_tags(combined)
}
