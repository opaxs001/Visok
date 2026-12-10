use crate::store::{Store, video_id};
use std::collections::HashMap;

pub struct Stats {
    pub total_plays: usize,
    pub unique_videos: usize,
    pub total_messages: usize,
    pub conversations: usize,
    pub sent: usize,
    pub received: usize,
    pub top_videos: Vec<(String, usize)>,
    pub top_chats: Vec<(String, usize)>,
    pub top_searches: Vec<(String, usize)>,
    pub by_month: Vec<(String, usize)>,
    pub by_hour: [usize; 24],
    pub by_weekday: [usize; 7],
    pub by_kind: Vec<(String, usize)>,
    pub first_record: String,
    pub last_record: String,
    pub external_count: usize,
}

pub struct ChatStats {
    pub total: usize,
    pub participants: Vec<(String, usize, f64)>,
    pub first: String,
    pub last: String,
    pub by_date: Vec<(String, usize)>,
    pub by_hour: [usize; 24],
    pub top_emojis: Vec<(String, usize)>,
    pub top_words: Vec<(String, usize)>,
    pub stickers: usize,
    pub videos: usize,
    pub links: usize,
}

fn parse_date(s: &str) -> Option<(i32, u32, u32, u32)> {
    if s.len() < 10 {
        return None;
    }
    let year: i32 = s.get(0..4)?.parse().ok()?;
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    let hour: u32 = if s.len() >= 13 {
        s.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(0)
    } else {
        0
    };
    Some((year, month, day, hour))
}

fn weekday(year: i32, month: u32, day: u32) -> usize {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year;
    if month < 3 {
        y -= 1;
    }
    let w = (y + y / 4 - y / 100 + y / 400 + t[(month - 1) as usize] as i32 + day as i32) % 7;
    w as usize
}

fn top_n(map: &HashMap<String, usize>, n: usize) -> Vec<(String, usize)> {
    let mut items: Vec<(String, usize)> = map.iter().map(|(k, v)| (k.clone(), *v)).collect();
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items.truncate(n);
    items
}

pub fn compute(store: &Store) -> Stats {
    let mut top_videos_map: HashMap<String, usize> = HashMap::new();
    let mut by_month_map: HashMap<String, usize> = HashMap::new();
    let mut first_record = String::new();
    let mut last_record = String::new();
    for (date, url) in &store.watches {
        let id = video_id(url);
        let key = if id.is_empty() { url.clone() } else { id };
        *top_videos_map.entry(key).or_insert(0) += 1;
        if date.len() >= 7 {
            *by_month_map.entry(date[..7].to_string()).or_insert(0) += 1;
        }
        if !date.is_empty() {
            if first_record.is_empty() || date < &first_record {
                first_record = date.clone();
            }
            if last_record.is_empty() || date > &last_record {
                last_record = date.clone();
            }
        }
    }
    let mut by_month: Vec<(String, usize)> = by_month_map.into_iter().collect();
    by_month.sort_by(|a, b| a.0.cmp(&b.0));

    let aggregates = store.message_aggregates().unwrap_or_default();
    let mut by_hour = [0usize; 24];
    let mut by_weekday = [0usize; 7];
    let mut by_kind_map: HashMap<String, usize> = HashMap::new();
    let mut sent = 0usize;
    let mut received = 0usize;
    let owner = store.owner.trim_start_matches('@').to_lowercase();
    for (stamp, kind, sender) in &aggregates {
        *by_kind_map.entry(kind.clone()).or_insert(0) += 1;
        if let Some((y, m, d, h)) = parse_date(stamp) {
            by_hour[(h % 24) as usize] += 1;
            by_weekday[weekday(y, m, d)] += 1;
        }
        if !owner.is_empty() && sender.trim_start_matches('@').to_lowercase() == owner {
            sent += 1;
        } else {
            received += 1;
        }
    }

    let chats = store.chats().unwrap_or_default();
    let mut top_chats: Vec<(String, usize)> = chats
        .iter()
        .map(|(name, count)| (name.clone(), *count as usize))
        .collect();
    top_chats.sort_by(|a, b| b.1.cmp(&a.1));

    let mut search_map: HashMap<String, usize> = HashMap::new();
    if let Some(rows) = store.sections.get("Búsquedas") {
        for (_, label, _) in rows {
            let term = label.split("  ·  ").next().unwrap_or(label).trim();
            if !term.is_empty() {
                *search_map.entry(term.to_string()).or_insert(0) += 1;
            }
        }
    }

    let external_count = store
        .sections
        .get("Actividad externa")
        .map(|v| v.len())
        .unwrap_or(0);

    Stats {
        total_plays: store.watches.len(),
        unique_videos: store.counts[1],
        total_messages: aggregates.len(),
        conversations: chats.len(),
        sent,
        received,
        top_videos: top_n(&top_videos_map, 10),
        top_chats: top_chats.into_iter().take(10).collect(),
        top_searches: top_n(&search_map, 10),
        by_month,
        by_hour,
        by_weekday,
        by_kind: top_n(&by_kind_map, 10),
        first_record,
        last_record,
        external_count,
    }
}

fn is_emoji(c: char) -> bool {
    let cp = c as u32;
    (0x1F000..=0x1FAFF).contains(&cp) || (0x2600..=0x27BF).contains(&cp)
}

pub fn chat_stats(store: &Store, chat: &str) -> ChatStats {
    let rows = store.conversation(chat).unwrap_or_default();
    let total = rows.len();
    let mut by_sender: HashMap<String, usize> = HashMap::new();
    let mut by_date_map: HashMap<String, usize> = HashMap::new();
    let mut by_hour = [0usize; 24];
    let mut stickers = 0usize;
    let mut videos = 0usize;
    let mut links = 0usize;
    let mut first = String::new();
    let mut last = String::new();
    for row in &rows {
        *by_sender.entry(row.sender.clone()).or_insert(0) += 1;
        if row.date.len() >= 10 {
            *by_date_map.entry(row.date[..10].to_string()).or_insert(0) += 1;
        }
        if let Some((_, _, _, h)) = parse_date(&row.date) {
            by_hour[(h % 24) as usize] += 1;
        }
        match row.kind.as_str() {
            "sticker" | "image" => stickers += 1,
            "video" => videos += 1,
            "link" => links += 1,
            _ => {}
        }
        if !row.date.is_empty() {
            if first.is_empty() || row.date < first {
                first = row.date.clone();
            }
            if last.is_empty() || row.date > last {
                last = row.date.clone();
            }
        }
    }
    let mut participants: Vec<(String, usize, f64)> = by_sender
        .into_iter()
        .map(|(name, count)| {
            let pct = if total > 0 {
                count as f64 * 100.0 / total as f64
            } else {
                0.0
            };
            (name, count, pct)
        })
        .collect();
    participants.sort_by(|a, b| b.1.cmp(&a.1));

    let mut by_date: Vec<(String, usize)> = by_date_map.into_iter().collect();
    by_date.sort_by(|a, b| a.0.cmp(&b.0));

    let bodies = store.conversation_bodies(chat).unwrap_or_default();
    let mut emoji_map: HashMap<String, usize> = HashMap::new();
    let mut word_map: HashMap<String, usize> = HashMap::new();
    for body in &bodies {
        for c in body.chars() {
            if is_emoji(c) {
                *emoji_map.entry(c.to_string()).or_insert(0) += 1;
            }
        }
        for word in body.split_whitespace() {
            let cleaned: String = word
                .trim_matches(|c: char| c.is_alphanumeric() == false)
                .to_lowercase();
            if cleaned.chars().count() >= 3 {
                *word_map.entry(cleaned).or_insert(0) += 1;
            }
        }
    }

    ChatStats {
        total,
        participants,
        first,
        last,
        by_date,
        by_hour,
        top_emojis: top_n(&emoji_map, 10),
        top_words: top_n(&word_map, 10),
        stickers,
        videos,
        links,
    }
}
