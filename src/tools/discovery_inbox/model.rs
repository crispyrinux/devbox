use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemCategory {
    Repo,
    Skill,
    Tool,
    Article,
    Video,
}

impl ItemCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Repo => "repo",
            Self::Skill => "skill",
            Self::Tool => "tool",
            Self::Article => "article",
            Self::Video => "video",
        }
    }
}

impl fmt::Display for ItemCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ItemCategory {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "repo" => Ok(Self::Repo),
            "skill" => Ok(Self::Skill),
            "tool" => Ok(Self::Tool),
            "article" => Ok(Self::Article),
            "video" => Ok(Self::Video),
            other => Err(format!("unsupported category: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemStatus {
    Inbox,
    Trying,
    Useful,
    Archived,
}

impl ItemStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Trying => "trying",
            Self::Useful => "useful",
            Self::Archived => "archived",
        }
    }
}

impl fmt::Display for ItemStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ItemStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "inbox" => Ok(Self::Inbox),
            "trying" => Ok(Self::Trying),
            "useful" => Ok(Self::Useful),
            "archived" => Ok(Self::Archived),
            other => Err(format!("unsupported status: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnrichmentStatus {
    None,
    Ok,
    Failed,
}

impl EnrichmentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Ok => "ok",
            Self::Failed => "failed",
        }
    }
}

impl FromStr for EnrichmentStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "none" => Ok(Self::None),
            "ok" => Ok(Self::Ok),
            "failed" => Ok(Self::Failed),
            other => Err(format!("unsupported enrichment_status: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryItem {
    pub id: String,
    pub url: String,
    pub title: String,
    pub category: ItemCategory,
    pub status: ItemStatus,
    pub source_host: String,
    pub github_owner: Option<String>,
    pub github_repo: Option<String>,
    pub description: String,
    pub language: Option<String>,
    pub stars: Option<i64>,
    pub tags: Vec<String>,
    pub notes: String,
    pub enrichment_status: EnrichmentStatus,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InboxCounts {
    pub all: i64,
    pub inbox: i64,
    pub trying: i64,
    pub useful: i64,
    pub archived: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct InboxListResponse {
    pub items: Vec<DiscoveryItem>,
    pub counts: InboxCounts,
}

#[derive(Debug, Deserialize)]
pub struct CreateItemRequest {
    pub url: String,
    pub title: Option<String>,
    pub category: Option<ItemCategory>,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
    pub auto_enrich: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateItemRequest {
    pub url: Option<String>,
    pub title: Option<String>,
    pub category: Option<ItemCategory>,
    pub status: Option<ItemStatus>,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListInboxQuery {
    pub q: Option<String>,
    pub status: Option<ItemStatus>,
    pub category: Option<ItemCategory>,
    pub tag: Option<String>,
}
