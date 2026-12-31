use crate::auth;
use crate::models::{AccountProfile, AccountStatus, AppSettings, DownloadedMedia, SubscribedChannel, VideoItem};
use anyhow::{anyhow, Result};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct LibraryDb {
    conn: Arc<Mutex<Connection>>,
}

impl LibraryDb {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init_schema(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    #[cfg(test)]
    pub fn open_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init_schema(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn init_schema(conn: &Connection) -> Result<()> {
        let video_cols = "id TEXT PRIMARY KEY, title TEXT, channel TEXT, channel_id TEXT, \
                          views_text TEXT, published_text TEXT, duration_text TEXT, \
                          thumbnail_url TEXT, avatar_url TEXT, is_live INTEGER, updated_at INTEGER";
        conn.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS watch_history ({video_cols});
             CREATE TABLE IF NOT EXISTS saved_videos ({video_cols});
             CREATE TABLE IF NOT EXISTS subscribed_channels (
                 channel_id TEXT PRIMARY KEY, channel_name TEXT, avatar_url TEXT, updated_at INTEGER
             );
             CREATE TABLE IF NOT EXISTS search_history (
                 query TEXT PRIMARY KEY, updated_at INTEGER
             );
             CREATE TABLE IF NOT EXISTS kv_settings (
                 key TEXT PRIMARY KEY, value TEXT
             );
             CREATE TABLE IF NOT EXISTS downloaded_media (
                 id TEXT PRIMARY KEY, video_id TEXT, title TEXT, channel TEXT,
                 media_type TEXT, quality TEXT, playlist_name TEXT, file_path TEXT,
                 size_bytes INTEGER, downloaded_at INTEGER
             );"
        ))?;
        Ok(())
    }

    fn now_ms() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| anyhow!("DB mutex poisoned"))
    }

    pub fn record_watch(&self, v: &VideoItem) -> Result<()> {
        if v.id.is_empty() {
            return Ok(());
        }
        let c = self.lock()?;
        c.execute(
            "INSERT OR REPLACE INTO watch_history VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                v.id,
                v.title,
                v.channel,
                v.channel_id,
                v.views_text,
                v.published_text,
                v.duration_text,
                v.thumbnail_url,
                v.channel_avatar_url,
                if v.is_live { 1 } else { 0 },
                Self::now_ms()
            ],
        )?;
        c.execute(
            "DELETE FROM watch_history WHERE id NOT IN (SELECT id FROM watch_history ORDER BY updated_at DESC LIMIT 200)",
            [],
        )?;
        Ok(())
    }

    pub fn get_watch_history(&self, limit: usize) -> Result<Vec<VideoItem>> {
        self.query_videos("watch_history", limit)
    }

    pub fn clear_watch_history(&self) -> Result<()> {
        self.lock()?.execute("DELETE FROM watch_history", [])?;
        Ok(())
    }

    pub fn is_saved(&self, id: &str) -> Result<bool> {
        let c = self.lock()?;
        let found: i64 = c.query_row(
            "SELECT COUNT(*) FROM saved_videos WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        Ok(found > 0)
    }

    pub fn toggle_saved(&self, v: &VideoItem) -> Result<bool> {
        if self.is_saved(&v.id)? {
            self.lock()?.execute("DELETE FROM saved_videos WHERE id = ?1", params![v.id])?;
            return Ok(false);
        }
        let c = self.lock()?;
        c.execute(
            "INSERT OR REPLACE INTO saved_videos VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                v.id,
                v.title,
                v.channel,
                v.channel_id,
                v.views_text,
                v.published_text,
                v.duration_text,
                v.thumbnail_url,
                v.channel_avatar_url,
                if v.is_live { 1 } else { 0 },
                Self::now_ms()
            ],
        )?;
        Ok(true)
    }

    pub fn get_saved_videos(&self) -> Result<Vec<VideoItem>> {
        self.query_videos("saved_videos", 300)
    }

    pub fn toggle_subscribed(&self, channel_id: &str, channel_name: &str, avatar_url: &str) -> Result<bool> {
        let key = if !channel_id.is_empty() { channel_id } else { channel_name };
        if key.is_empty() {
            return Ok(false);
        }
        let c = self.lock()?;
        let exists: i64 = c.query_row(
            "SELECT COUNT(*) FROM subscribed_channels WHERE channel_id = ?1",
            params![key],
            |r| r.get(0),
        )?;
        if exists > 0 {
            c.execute("DELETE FROM subscribed_channels WHERE channel_id = ?1", params![key])?;
            Ok(false)
        } else {
            c.execute(
                "INSERT OR REPLACE INTO subscribed_channels VALUES (?1,?2,?3,?4)",
                params![key, channel_name, avatar_url, Self::now_ms()],
            )?;
            Ok(true)
        }
    }

    pub fn get_subscriptions(&self) -> Result<Vec<SubscribedChannel>> {
        let c = self.lock()?;
        let mut stmt = c.prepare(
            "SELECT channel_id, channel_name, avatar_url FROM subscribed_channels ORDER BY updated_at DESC LIMIT 200",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SubscribedChannel {
                channel_id: r.get(0)?,
                channel_name: r.get(1)?,
                avatar_url: r.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn record_search(&self, query: &str) -> Result<()> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(());
        }
        let c = self.lock()?;
        c.execute(
            "INSERT OR REPLACE INTO search_history (query, updated_at) VALUES (?1, ?2)",
            params![q, Self::now_ms()],
        )?;
        c.execute(
            "DELETE FROM search_history WHERE query NOT IN (SELECT query FROM search_history ORDER BY updated_at DESC LIMIT 30)",
            [],
        )?;
        Ok(())
    }

    pub fn get_search_history(&self, limit: usize) -> Result<Vec<String>> {
        let c = self.lock()?;
        let mut stmt = c.prepare(
            "SELECT query FROM search_history ORDER BY updated_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| r.get(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_search_history(&self) -> Result<()> {
        self.lock()?.execute("DELETE FROM search_history", [])?;
        Ok(())
    }

    pub fn get_kv(&self, key: &str) -> Option<String> {
        let c = self.conn.lock().ok()?;
        c.query_row(
            "SELECT value FROM kv_settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .ok()
    }

    pub fn set_kv(&self, key: &str, value: &str) -> Result<()> {
        self.lock()?.execute(
            "INSERT OR REPLACE INTO kv_settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn del_kv(&self, key: &str) -> Result<()> {
        self.lock()?.execute("DELETE FROM kv_settings WHERE key = ?1", params![key])?;
        Ok(())
    }

    pub fn get_settings(&self) -> AppSettings {
        let mut s = AppSettings::default();
        if let Some(v) = self.get_kv("dark_theme") {
            s.dark_theme = v != "0" && v != "false";
        }
        if let Some(v) = self.get_kv("default_quality") {
            if !v.is_empty() {
                s.default_quality = v;
            }
        }
        if let Some(v) = self.get_kv("autoplay_next") {
            s.autoplay_next = v != "0" && v != "false";
        }
        if let Some(v) = self.get_kv("close_to_tray") {
            s.close_to_tray = v != "0" && v != "false";
        }
        if let Some(v) = self.get_kv("custom_mirror_url") {
            s.custom_mirror_url = v;
        }
        if let Some(v) = self.get_kv("download_dir") {
            s.download_dir = v;
        }
        if let Some(v) = self.get_kv("group_by_playlist") {
            s.group_by_playlist = v != "0" && v != "false";
        }
        if let Some(v) = self.get_kv("language") {
            s.language = if v.eq_ignore_ascii_case("en") { "en".to_string() } else { "vi".to_string() };
        }
        s
    }

    pub fn save_settings(&self, s: &AppSettings) -> Result<()> {
        self.set_kv("dark_theme", if s.dark_theme { "1" } else { "0" })?;
        self.set_kv("default_quality", &s.default_quality)?;
        self.set_kv("autoplay_next", if s.autoplay_next { "1" } else { "0" })?;
        self.set_kv("close_to_tray", if s.close_to_tray { "1" } else { "0" })?;
        self.set_kv("custom_mirror_url", s.custom_mirror_url.trim())?;
        self.set_kv("download_dir", s.download_dir.trim())?;
        self.set_kv("group_by_playlist", if s.group_by_playlist { "1" } else { "0" })?;
        self.set_kv("language", if s.language.eq_ignore_ascii_case("en") { "en" } else { "vi" })?;
        Ok(())
    }

    pub fn record_download(&self, item: &DownloadedMedia) -> Result<()> {
        let c = self.lock()?;
        c.execute(
            "INSERT OR REPLACE INTO downloaded_media \
             (id, video_id, title, channel, media_type, quality, playlist_name, file_path, size_bytes, downloaded_at) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                item.id,
                item.video_id,
                item.title,
                item.channel,
                item.media_type,
                item.quality,
                item.playlist_name,
                item.file_path,
                item.size_bytes,
                item.downloaded_at
            ],
        )?;
        Ok(())
    }

    pub fn get_downloads(&self) -> Result<Vec<DownloadedMedia>> {
        let c = self.lock()?;
        let mut stmt = c.prepare(
            "SELECT id, video_id, title, channel, media_type, quality, playlist_name, \
             file_path, size_bytes, downloaded_at FROM downloaded_media ORDER BY downloaded_at DESC LIMIT 500",
        )?;
        let rows = stmt.query_map([], |r| {
            let file_path: String = r.get(7)?;
            let exists = std::path::Path::new(&file_path).is_file();
            Ok(DownloadedMedia {
                id: r.get(0)?,
                video_id: r.get(1)?,
                title: r.get(2)?,
                channel: r.get(3)?,
                media_type: r.get(4)?,
                quality: r.get(5)?,
                playlist_name: r.get(6)?,
                file_path,
                size_bytes: r.get(8)?,
                downloaded_at: r.get(9)?,
                exists,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_download_by_id(&self, id: &str) -> Result<Option<DownloadedMedia>> {
        let c = self.lock()?;
        let mut stmt = c.prepare(
            "SELECT id, video_id, title, channel, media_type, quality, playlist_name, \
             file_path, size_bytes, downloaded_at FROM downloaded_media WHERE id = ?1 LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![id], |r| {
            let file_path: String = r.get(7)?;
            let exists = std::path::Path::new(&file_path).is_file();
            Ok(DownloadedMedia {
                id: r.get(0)?,
                video_id: r.get(1)?,
                title: r.get(2)?,
                channel: r.get(3)?,
                media_type: r.get(4)?,
                quality: r.get(5)?,
                playlist_name: r.get(6)?,
                file_path,
                size_bytes: r.get(8)?,
                downloaded_at: r.get(9)?,
                exists,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn delete_download(&self, id: &str) -> Result<()> {
        self.lock()?.execute("DELETE FROM downloaded_media WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_auth_cookie(&self) -> String {
        self.get_kv("auth_cookie").unwrap_or_default()
    }

    pub fn set_auth_cookie(&self, raw: &str) -> Result<bool> {
        let norm = auth::parse_cookie_input(raw);
        let valid = auth::has_valid_cookie(&norm);
        self.set_kv("auth_cookie", &norm)?;
        self.set_kv("account_label", if valid { "Cookie (SAPISID)" } else { "" })?;
        Ok(valid)
    }

    pub fn set_account_profile(&self, p: &AccountProfile) -> Result<()> {
        self.set_kv("account_name", p.name.trim())?;
        self.set_kv("account_handle", p.handle.trim())?;
        self.set_kv("account_email", p.email.trim())?;
        self.set_kv("account_avatar", p.avatar_url.trim())?;
        if !p.name.trim().is_empty() {
            self.set_kv("account_label", p.name.trim())?;
        }
        Ok(())
    }

    pub fn get_account_status(&self) -> AccountStatus {
        let cookie = self.get_auth_cookie();
        let has_cookie = auth::has_valid_cookie(&cookie);
        let oauth_access = self.get_kv("oauth_access").unwrap_or_default();
        let signed_in = has_cookie || !oauth_access.is_empty();
        let label = self.get_kv("account_label").unwrap_or_default();
        AccountStatus {
            signed_in,
            label,
            has_cookie,
            oauth_client_id: self.get_kv("oauth_client_id").unwrap_or_default(),
            name: self.get_kv("account_name").unwrap_or_default(),
            handle: self.get_kv("account_handle").unwrap_or_default(),
            email: self.get_kv("account_email").unwrap_or_default(),
            avatar_url: self.get_kv("account_avatar").unwrap_or_default(),
        }
    }

    pub fn clear_account(&self) -> Result<()> {
        for k in [
            "auth_cookie",
            "oauth_access",
            "oauth_refresh",
            "oauth_exp",
            "account_label",
            "account_name",
            "account_handle",
            "account_email",
            "account_avatar",
        ] {
            self.del_kv(k)?;
        }
        Ok(())
    }

    pub fn get_habit_seeds(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut push_seed = |raw: &str| {
            let trimmed = raw.trim();
            if trimmed.chars().count() < 2 {
                return;
            }
            let key = trimmed.to_lowercase();
            if seen.insert(key) && out.len() < 12 {
                out.push(trimmed.to_string());
            }
        };

        if let Ok(searches) = self.get_search_history(6) {
            for s in searches.iter().take(4) {
                push_seed(s);
            }
        }
        if let Ok(hist) = self.get_watch_history(15) {
            for v in hist.iter().take(6) {
                if !v.channel.trim().is_empty() && !v.channel.eq_ignore_ascii_case("youtube") {
                    push_seed(&v.channel);
                }
                let kw = clean_title_seed(&v.title);
                if !kw.is_empty() {
                    push_seed(&kw);
                }
            }
        }
        if let Ok(saved) = self.get_saved_videos() {
            for v in saved.iter().take(4) {
                if !v.channel.trim().is_empty() {
                    push_seed(&v.channel);
                } else {
                    let kw = clean_title_seed(&v.title);
                    if !kw.is_empty() {
                        push_seed(&kw);
                    }
                }
            }
        }
        if let Ok(subs) = self.get_subscriptions() {
            for s in subs.iter().take(4) {
                push_seed(&s.channel_name);
            }
        }
        out
    }

    fn query_videos(&self, table: &str, limit: usize) -> Result<Vec<VideoItem>> {
        let c = self.lock()?;
        let sql = format!(
            "SELECT id, title, channel, channel_id, views_text, published_text, duration_text, \
             thumbnail_url, avatar_url, is_live FROM {table} ORDER BY updated_at DESC LIMIT ?1"
        );
        let mut stmt = c.prepare(&sql)?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok(VideoItem {
                id: r.get(0)?,
                title: r.get(1)?,
                channel: r.get(2)?,
                channel_id: r.get(3)?,
                views_text: r.get(4)?,
                published_text: r.get(5)?,
                duration_text: r.get(6)?,
                thumbnail_url: r.get(7)?,
                channel_avatar_url: r.get(8)?,
                is_live: r.get::<_, i64>(9)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}

fn clean_title_seed(title: &str) -> String {
    let mut cleaned = String::with_capacity(title.len());
    let mut skip_depth = 0usize;
    for ch in title.chars() {
        match ch {
            '[' | '(' | '【' => skip_depth += 1,
            ']' | ')' | '】' => skip_depth = skip_depth.saturating_sub(1),
            _ if skip_depth == 0 => cleaned.push(ch),
            _ => {}
        }
    }
    let words: Vec<&str> = cleaned
        .split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')
        .filter(|w| !w.is_empty() && !w.starts_with('#') && w.chars().count() >= 2)
        .take(5)
        .collect();
    if words.len() >= 2 {
        words.join(" ")
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_crud() {
        let db = LibraryDb::open_memory().unwrap();
        let v = VideoItem {
            id: "60ItHLz5WEA".into(),
            title: "Faded".into(),
            channel: "Alan Walker".into(),
            channel_id: "UC1".into(),
            views_text: "4T".into(),
            published_text: "11y".into(),
            duration_text: "3:33".into(),
            thumbnail_url: "https://i.ytimg.com/vi/60ItHLz5WEA/hqdefault.jpg".into(),
            channel_avatar_url: String::new(),
            is_live: false,
        };
        db.record_watch(&v).unwrap();
        assert_eq!(db.get_watch_history(10).unwrap().len(), 1);
        assert!(db.toggle_saved(&v).unwrap());
        assert!(db.is_saved("60ItHLz5WEA").unwrap());
        assert!(!db.toggle_saved(&v).unwrap());
        db.record_search("sơn tùng").unwrap();
        assert_eq!(db.get_search_history(5).unwrap()[0], "sơn tùng");
        assert!(db.toggle_subscribed("UC1", "Alan Walker", "").unwrap());
        assert_eq!(db.get_subscriptions().unwrap().len(), 1);

        let mut st = db.get_settings();
        st.download_dir = r"D:\Films".into();
        st.group_by_playlist = true;
        db.save_settings(&st).unwrap();
        let st2 = db.get_settings();
        assert_eq!(st2.download_dir, r"D:\Films");
        assert!(st2.group_by_playlist);

        let dm = DownloadedMedia {
            id: "dl_test_1".into(),
            video_id: "60ItHLz5WEA".into(),
            title: "Faded".into(),
            channel: "Alan Walker".into(),
            media_type: "video".into(),
            quality: "720p HD".into(),
            playlist_name: "Alan Walker Hits".into(),
            file_path: r"D:\Films\Alan Walker Hits\01 - Faded_720p.mp4".into(),
            size_bytes: 123456,
            downloaded_at: 1000,
            exists: false,
        };
        db.record_download(&dm).unwrap();
        let list = db.get_downloads().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].playlist_name, "Alan Walker Hits");
        assert!(db.get_download_by_id("dl_test_1").unwrap().is_some());
        db.delete_download("dl_test_1").unwrap();
        assert!(db.get_downloads().unwrap().is_empty());
    }
}
