use std::{
    ops::Deref,
    sync::OnceLock,
};

use dandanapi_client::*;
use mutsumi::Danmaku;
use serde::{
    Deserialize,
    Serialize,
};

use crate::ui::{
    models::SETTINGS,
    mpv::danmaku::DanmakuExt,
};

const X_APPID: &str = "e9imrhcexn";
pub const OFFICIAL_DANMAKU_API_URL: &str = "https://api.dandanplay.net";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DanmakuApiSource {
    pub name: String,
    pub base_url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub is_official: bool,
}

fn default_true() -> bool {
    true
}

impl DanmakuApiSource {
    pub fn official() -> Self {
        Self {
            name: "DandanPlay Official".to_string(),
            base_url: OFFICIAL_DANMAKU_API_URL.to_string(),
            enabled: true,
            is_official: true,
        }
    }

    pub fn custom(name: String, base_url: String) -> Self {
        let trimmed_url = base_url.trim().trim_end_matches('/').to_string();
        let display_name = if name.trim().is_empty() {
            trimmed_url.clone()
        } else {
            name.trim().to_string()
        };
        Self {
            name: display_name,
            base_url: trimmed_url,
            enabled: true,
            is_official: false,
        }
    }
}

pub fn load_api_sources() -> Vec<DanmakuApiSource> {
    let raw = SETTINGS.mpv_danmaku_api_sources();
    let parsed: Vec<DanmakuApiSource> = serde_json::from_str(&raw).unwrap_or_default();
    if parsed.is_empty() {
        vec![DanmakuApiSource::official()]
    } else {
        parsed
    }
}

pub fn save_api_sources(sources: &[DanmakuApiSource]) -> anyhow::Result<()> {
    let json = serde_json::to_string(sources)?;
    SETTINGS.set_mpv_danmaku_api_sources(&json)?;
    Ok(())
}

pub fn enabled_api_sources() -> Vec<DanmakuApiSource> {
    load_api_sources()
        .into_iter()
        .filter(|s| s.enabled && !s.base_url.trim().is_empty())
        .collect()
}

pub fn find_source_by_url(url: Option<&str>) -> DanmakuApiSource {
    let sources = load_api_sources();
    if let Some(target) = url.map(|u| u.trim_end_matches('/'))
        && let Some(found) = sources
            .iter()
            .find(|s| s.base_url.trim_end_matches('/') == target)
    {
        return found.clone();
    }
    sources
        .into_iter()
        .find(|s| s.enabled && !s.base_url.trim().is_empty())
        .unwrap_or_else(DanmakuApiSource::official)
}

#[derive(Clone)]
pub struct DanmakuClient {
    inner: DanDanClient,
    source: DanmakuApiSource,
}

impl DanmakuClient {
    fn ensure_official_auth() {
        static INIT: OnceLock<()> = OnceLock::new();
        INIT.get_or_init(|| {
            if DanDanClient::init(X_APPID.to_string(), yzlm::yzlm()).is_err() {
                tracing::warn!("DanDanClient already initialized, using existing instance...");
            }
        });
    }

    pub fn for_source(source: DanmakuApiSource) -> Self {
        if source.is_official {
            Self::ensure_official_auth();
        }
        let inner = DanDanClient::for_base_url(source.base_url.clone(), source.is_official);
        Self { inner, source }
    }

    pub fn instance() -> Option<Self> {
        let source = enabled_api_sources()
            .into_iter()
            .next()
            .unwrap_or_else(DanmakuApiSource::official);
        Some(Self::for_source(source))
    }

    pub fn source(&self) -> &DanmakuApiSource {
        &self.source
    }
}

impl Deref for DanmakuClient {
    type Target = DanDanClient;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DanmakuClient {
    pub async fn search_anime_details(
        &self, keyword: String, anime_type: AnimeType,
    ) -> anyhow::Result<Vec<SearchAnimeDetails>> {
        Ok(self
            .route(SearchSearchAnime {
                params: SearchSearchAnimeParams {
                    keyword,
                    r#type: anime_type,
                    v2: true,
                },
            })
            .await?
            .animes
            .unwrap_or_default())
    }

    pub async fn search_animes(
        &self, params: SearchSearchEpisodesParams,
    ) -> anyhow::Result<Vec<SearchEpisodesAnime>> {
        Ok(self
            .route(SearchSearchEpisodes { params })
            .await?
            .animes
            .unwrap_or_default())
    }

    pub async fn search_episode(
        &self, params: SearchSearchEpisodesParams,
    ) -> anyhow::Result<Option<(i64, String)>> {
        let anime = self.search_animes(params).await?;

        Ok(Self::first_episode_match(anime))
    }

    pub async fn search_episode_across_sources(
        sources: Vec<DanmakuApiSource>, params: SearchSearchEpisodesParams,
    ) -> anyhow::Result<Option<(DanmakuApiSource, i64, String)>> {
        let mut last_error = None;
        for source in sources {
            if !source.enabled || source.base_url.trim().is_empty() {
                continue;
            }
            let client = Self::for_source(source.clone());
            match client.search_episode(params.clone()).await {
                Ok(Some((episode_id, item_name))) => {
                    return Ok(Some((source, episode_id, item_name)));
                }
                Ok(None) => continue,
                Err(err) => {
                    tracing::warn!(
                        "Danmaku source '{}' ({}) failed: {err}",
                        source.name,
                        source.base_url
                    );
                    last_error = Some(err);
                }
            }
        }
        if let Some(err) = last_error {
            Err(err)
        } else {
            Ok(None)
        }
    }

    fn first_episode_match(animes: Vec<SearchEpisodesAnime>) -> Option<(i64, String)> {
        animes.into_iter().find_map(|anime| {
            let anime_title = anime.anime_title.unwrap_or_default();
            anime
                .episodes
                .unwrap_or_default()
                .into_iter()
                .find_map(|episode| {
                    let episode_id = episode.episode_id?;
                    let episode_title = episode.episode_title.unwrap_or_default();
                    let item_name = match (episode_title.is_empty(), anime_title.is_empty()) {
                        (false, false) => format!("{episode_title} - {anime_title}"),
                        (false, true) => episode_title,
                        (true, false) => anime_title.clone(),
                        (true, true) => String::new(),
                    };
                    Some((episode_id, item_name))
                })
        })
    }

    pub async fn get_comments_with_options(
        &self, episode_id: i64, with_related: bool, ch_convert: i32,
    ) -> anyhow::Result<Option<Vec<Danmaku>>> {
        let response = self
            .route(CommentGetComment {
                episode_id,
                params: CommentGetCommentParams {
                    from: 0,
                    with_related,
                    ch_convert: ch_convert.clamp(0, 2),
                },
            })
            .await?;

        let Some(comments) = response.comments else {
            return Ok(None);
        };

        let danmaku = comments
            .into_iter()
            .map(DanmakuExt::into_danmaku)
            .filter(|danmaku| !danmaku.content.is_empty())
            .collect::<Vec<_>>();

        Ok((!danmaku.is_empty()).then_some(danmaku))
    }

    #[allow(dead_code)]
    pub async fn get_comments(&self, episode_id: i64) -> anyhow::Result<Option<Vec<Danmaku>>> {
        self.get_comments_with_options(episode_id, true, 0).await
    }
}
