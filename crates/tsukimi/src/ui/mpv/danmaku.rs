use std::collections::HashMap;

use dandanapi_client::CommentData;
use mutsumi::*;

const DUPLICATE_MERGE_WINDOW_MS: f64 = 12_000.0;

#[derive(Debug, Clone, Default)]
pub struct DanmakuFilterOptions {
    pub merge_duplicate: bool,
    pub blacklist_words: String,
}

pub fn parse_blacklist_words(raw: &str) -> Vec<String> {
    raw.split([',', '，', ';', '；', '\n'])
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn process_danmaku(raw: &[Danmaku], opts: &DanmakuFilterOptions) -> Vec<Danmaku> {
    let blacklist = parse_blacklist_words(&opts.blacklist_words);
    let mut filtered: Vec<Danmaku> = raw
        .iter()
        .filter(|d| !d.content.trim().is_empty())
        .filter(|d| {
            if blacklist.is_empty() {
                return true;
            }
            let lower = d.content.to_lowercase();
            !blacklist.iter().any(|word| lower.contains(word))
        })
        .cloned()
        .collect();

    if !opts.merge_duplicate {
        return filtered;
    }

    filtered.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut merged: Vec<(Danmaku, usize)> = Vec::with_capacity(filtered.len());
    let mut last_seen: HashMap<String, usize> = HashMap::new();

    for item in filtered {
        let key = item.content.trim().to_lowercase();
        if let Some(&idx) = last_seen.get(&key)
            && (item.start - merged[idx].0.start).abs() <= DUPLICATE_MERGE_WINDOW_MS
        {
            merged[idx].1 += 1;
            continue;
        }
        let idx = merged.len();
        last_seen.insert(key, idx);
        merged.push((item, 1));
    }

    merged
        .into_iter()
        .map(|(mut danmaku, count)| {
            if count > 1 {
                danmaku.content = format!("{} ×{count}", danmaku.content.trim());
            }
            danmaku
        })
        .collect()
}

pub fn compute_danmaku_heatmap(
    danmaku: &[Danmaku], duration_ms: f64, buckets: usize,
) -> Vec<f32> {
    if danmaku.is_empty() || !duration_ms.is_finite() || duration_ms <= 0.0 || buckets == 0 {
        return Vec::new();
    }

    let mut counts = vec![0.0_f32; buckets];
    for item in danmaku {
        if !item.start.is_finite() || item.start < 0.0 {
            continue;
        }
        let ratio = (item.start / duration_ms).clamp(0.0, 0.999_999);
        let idx = (ratio * buckets as f64) as usize;
        counts[idx.min(buckets - 1)] += 1.0;
    }

    // Smooth with a lightweight 3-point kernel [0.25, 0.5, 0.25]
    let mut smoothed = vec![0.0_f32; buckets];
    for i in 0..buckets {
        let prev = if i > 0 { counts[i - 1] } else { counts[i] };
        let next = if i + 1 < buckets {
            counts[i + 1]
        } else {
            counts[i]
        };
        smoothed[i] = 0.25 * prev + 0.5 * counts[i] + 0.25 * next;
    }

    let max_val = smoothed.iter().copied().fold(0.0_f32, f32::max);
    if max_val <= 0.0 {
        return Vec::new();
    }

    smoothed.into_iter().map(|v| (v / max_val).clamp(0.0, 1.0)).collect()
}

pub trait DanmakuExt {
    fn into_danmaku(self) -> Danmaku;
}

impl DanmakuExt for CommentData {
    fn into_danmaku(self) -> Danmaku {
        let Some(m) = self.m else {
            return Danmaku {
                content: String::new(),
                start: 0.0,
                color: Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                },
                mode: DanmakuMode::Scroll,
            };
        };

        let Some(p) = self.p else {
            return Danmaku {
                content: m,
                start: 0.0,
                color: Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                mode: DanmakuMode::Scroll,
            };
        };

        let parts: Vec<&str> = p.split(',').collect();
        let start = parts
            .first()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or_default();
        let mode = parts
            .get(1)
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or_default();
        let color = parts
            .get(2)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or_default();

        Danmaku {
            content: m,
            start: start * 1000.0,
            color: Color {
                r: ((color >> 16) & 0xFF) as u8,
                g: ((color >> 8) & 0xFF) as u8,
                b: (color & 0xFF) as u8,
                a: 255,
            },
            mode: match mode {
                4 => DanmakuMode::BottomCenter,
                5 => DanmakuMode::TopCenter,
                _ => DanmakuMode::Scroll,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_dandanplay_comment_parameters() {
        let top = CommentData {
            cid: None,
            p: Some("12.5,5,16711680,0".to_owned()),
            m: Some("top".to_owned()),
        }
        .into_danmaku();
        assert_eq!(top.content, "top");
        assert_eq!(top.start, 12_500.0);
        assert_eq!(
            (top.color.r, top.color.g, top.color.b, top.color.a),
            (255, 0, 0, 255)
        );
        assert_eq!(top.mode, DanmakuMode::TopCenter);

        let bottom = CommentData {
            cid: None,
            p: Some("1,4,255,0".to_owned()),
            m: Some("bottom".to_owned()),
        }
        .into_danmaku();
        assert_eq!(bottom.mode, DanmakuMode::BottomCenter);
    }

    #[test]
    fn filters_blacklist_words_and_merges_duplicates() {
        let items = vec![
            Danmaku {
                content: "哈哈哈".to_owned(),
                start: 1_000.0,
                color: Color::default(),
                mode: DanmakuMode::Scroll,
            },
            Danmaku {
                content: " 哈哈哈 ".to_owned(),
                start: 4_000.0,
                color: Color::default(),
                mode: DanmakuMode::Scroll,
            },
            Danmaku {
                content: "剧透预警".to_owned(),
                start: 5_000.0,
                color: Color::default(),
                mode: DanmakuMode::Scroll,
            },
            Danmaku {
                content: "哈哈哈".to_owned(),
                start: 20_000.0,
                color: Color::default(),
                mode: DanmakuMode::Scroll,
            },
        ];

        let opts = DanmakuFilterOptions {
            merge_duplicate: true,
            blacklist_words: "剧透，广告".to_owned(),
        };
        let processed = process_danmaku(&items, &opts);
        assert_eq!(processed.len(), 2);
        assert_eq!(processed[0].content, "哈哈哈 ×2");
        assert_eq!(processed[1].content, "哈哈哈");
    }

    #[test]
    fn computes_normalized_danmaku_heatmap() {
        let items = vec![
            Danmaku {
                content: "a".to_owned(),
                start: 10_000.0,
                color: Color::default(),
                mode: DanmakuMode::Scroll,
            },
            Danmaku {
                content: "b".to_owned(),
                start: 10_500.0,
                color: Color::default(),
                mode: DanmakuMode::Scroll,
            },
            Danmaku {
                content: "c".to_owned(),
                start: 90_000.0,
                color: Color::default(),
                mode: DanmakuMode::Scroll,
            },
        ];

        let heatmap = compute_danmaku_heatmap(&items, 100_000.0, 10);
        assert_eq!(heatmap.len(), 10);
        assert!((heatmap[1] - 1.0).abs() < 1e-4);
        assert!(heatmap[9] > 0.0 && heatmap[9] < 1.0);
    }

    #[test]
    fn deserializes_minimal_third_party_dandan_json() {
        let json = r#"{
            "animes": [
                {
                    "animeId": "1001",
                    "animeTitle": "测试剧集",
                    "type": "电视剧",
                    "episodes": [
                        {
                            "episodeId": 9001,
                            "episodeTitle": "第2集",
                            "url": "https://example.com/2"
                        }
                    ]
                }
            ]
        }"#;
        let parsed: dandanapi_client::SearchEpisodesResponse =
            serde_json::from_str(json).expect("should parse minimal third-party response");
        let animes = parsed.animes.unwrap();
        assert_eq!(animes.len(), 1);
        assert_eq!(animes[0].anime_id, Some(1001));
        assert_eq!(
            animes[0].episodes.as_ref().unwrap()[0].episode_id,
            Some(9001)
        );
    }
}
