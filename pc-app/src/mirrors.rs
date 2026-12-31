use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DIRECTORY_URL: &str = "http://144.31.189.129/notPipe.json";
const REFRESH_INTERVAL: Duration = Duration::from_secs(30 * 60);

struct MirrorState {
    invidious: Vec<String>,
    piped: Vec<String>,
    custom_mirror: String,
    last_refresh: Option<Instant>,
    refreshing: bool,
}

#[derive(Clone)]
pub struct MirrorPool {
    state: Arc<Mutex<MirrorState>>,
}

impl Default for MirrorPool {
    fn default() -> Self {
        Self::new()
    }
}

impl MirrorPool {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(MirrorState {
                invidious: vec![
                    "http://you.dwyu.tw".to_string(),
                    "http://inv.violethair.org".to_string(),
                    "http://invidious.malooma.bzh".to_string(),
                    "http://inv.dashy.a3x.dn.nyx.im".to_string(),
                    "http://utube.cyrus-ng.com".to_string(),
                    "http://invidious.dhnetwork.de".to_string(),
                    "https://yewtu.be".to_string(),
                    "https://inv.nadeko.net".to_string(),
                    "http://invidious.culturegremlin.club".to_string(),
                    "http://nate-stockhaus.amishcrabs.pics".to_string(),
                ],
                piped: vec!["https://api.piped.private.coffee".to_string()],
                custom_mirror: String::new(),
                last_refresh: None,
                refreshing: false,
            })),
        }
    }

    pub fn set_custom_mirror(&self, url: &str) {
        if let Ok(mut st) = self.state.lock() {
            st.custom_mirror = normalize(url);
        }
    }

    pub fn get_invidious_mirrors(&self) -> Vec<String> {
        let Ok(st) = self.state.lock() else {
            return vec!["http://you.dwyu.tw".to_string()];
        };
        let mut out = Vec::new();
        if !st.custom_mirror.is_empty() && !st.custom_mirror.contains("piped") {
            push_unique(&mut out, &st.custom_mirror);
        }
        for m in &st.invidious {
            push_unique(&mut out, m);
        }
        out
    }

    pub fn get_piped_mirrors(&self) -> Vec<String> {
        let Ok(st) = self.state.lock() else {
            return vec!["https://api.piped.private.coffee".to_string()];
        };
        let mut out = Vec::new();
        if !st.custom_mirror.is_empty() && st.custom_mirror.contains("piped") {
            push_unique(&mut out, &st.custom_mirror);
        }
        for m in &st.piped {
            push_unique(&mut out, m);
        }
        out
    }

    pub fn report_success(&self, url: &str) {
        let n = normalize(url);
        if n.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            move_front(&mut st.invidious, &n);
            move_front(&mut st.piped, &n);
        }
    }

    pub fn report_failure(&self, url: &str) {
        let n = normalize(url);
        if n.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            move_back(&mut st.invidious, &n);
            move_back(&mut st.piped, &n);
        }
    }

    pub fn rotate_first_to_back(&self) {
        if let Ok(mut st) = self.state.lock() {
            if st.invidious.len() > 1 {
                let first = st.invidious.remove(0);
                st.invidious.push(first);
            }
        }
    }

    pub fn parse_directory_json(&self, json_str: &str) -> usize {
        let Ok(root) = serde_json::from_str::<Value>(json_str) else {
            return 0;
        };
        let Ok(mut st) = self.state.lock() else {
            return 0;
        };
        let mut added = 0usize;
        if let Some(arr) = root.get("invidious").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(u) = item.as_str() {
                    let n = normalize(u);
                    if is_usable(&n) && push_unique(&mut st.invidious, &n) {
                        added += 1;
                    }
                }
            }
        }
        if let Some(arr) = root.get("piped").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(u) = item.as_str() {
                    let n = normalize(u);
                    if is_usable(&n) && push_unique(&mut st.piped, &n) {
                        added += 1;
                    }
                }
            }
        }
        added
    }

    pub fn refresh_async(&self, client: reqwest::Client) {
        let should_run = {
            let Ok(mut st) = self.state.lock() else {
                return;
            };
            let stale = st
                .last_refresh
                .map(|t| t.elapsed() >= REFRESH_INTERVAL)
                .unwrap_or(true);
            if st.refreshing || !stale {
                false
            } else {
                st.refreshing = true;
                st.last_refresh = Some(Instant::now());
                true
            }
        };
        if !should_run {
            return;
        }
        let pool = self.clone();
        tokio::spawn(async move {
            if let Ok(resp) = client
                .get(DIRECTORY_URL)
                .timeout(Duration::from_secs(4))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(text) = resp.text().await {
                        let _ = pool.parse_directory_json(&text);
                    }
                }
            }
            if let Ok(mut st) = pool.state.lock() {
                st.refreshing = false;
            }
        });
    }
}

fn normalize(u: &str) -> String {
    u.trim().trim_end_matches('/').to_string()
}

fn is_usable(u: &str) -> bool {
    u.starts_with("http://") || u.starts_with("https://")
}

fn push_unique(list: &mut Vec<String>, u: &str) -> bool {
    let n = normalize(u);
    if n.is_empty() || list.iter().any(|x| x == &n) {
        return false;
    }
    list.push(n);
    true
}

fn move_front(list: &mut Vec<String>, u: &str) {
    if let Some(i) = list.iter().position(|x| x == u) {
        if i > 0 {
            let item = list.remove(i);
            list.insert(0, item);
        }
    }
}

fn move_back(list: &mut Vec<String>, u: &str) {
    if let Some(i) = list.iter().position(|x| x == u) {
        if i + 1 < list.len() {
            let item = list.remove(i);
            list.push(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mirror_pool_sticky_ordering() {
        let pool = MirrorPool::new();
        let added = pool.parse_directory_json(
            r#"{"invidious":["http://you.dwyu.tw/","http://fast.example:3000"],"piped":["https://piped2.example"]}"#,
        );
        assert_eq!(added, 2);
        pool.report_success("http://fast.example:3000");
        assert_eq!(pool.get_invidious_mirrors()[0], "http://fast.example:3000");
        pool.report_failure("http://fast.example:3000");
        let invs = pool.get_invidious_mirrors();
        assert_eq!(invs[invs.len() - 1], "http://fast.example:3000");
    }

    #[test]
    fn test_verified_seeds_and_rotate() {
        let pool = MirrorPool::new();
        let invs = pool.get_invidious_mirrors();
        assert_eq!(invs[0], "http://you.dwyu.tw");
        assert_eq!(invs[1], "http://inv.violethair.org");
        assert_eq!(invs[2], "http://invidious.malooma.bzh");
        assert_eq!(invs[3], "http://inv.dashy.a3x.dn.nyx.im");
        assert_eq!(invs[4], "http://utube.cyrus-ng.com");
        assert_eq!(invs[5], "http://invidious.dhnetwork.de");
        let first = invs[0].clone();
        pool.rotate_first_to_back();
        let after = pool.get_invidious_mirrors();
        assert_ne!(after[0], first);
        assert_eq!(after[after.len() - 1], first);
    }
}
