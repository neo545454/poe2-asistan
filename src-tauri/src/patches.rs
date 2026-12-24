//! Patch notları: PoE2 Wiki'nin herkese açık API'sinden resmi notların metni.
use serde_json::{json, Value};
use std::{fs, path::Path, time::Duration};

const API: &str = "https://www.poe2wiki.net/api.php";
/// Listede gösterilen son sürüm sayısı.
const COUNT: usize = 8;

/// "Version 1.0.0b" → (1, 0, 0, 'b'); başka sayfalar elenir.
fn version(title: &str) -> Option<(u32, u32, u32, char)> {
    let text = title.strip_prefix("Version ")?;
    let letter = text.chars().last().filter(char::is_ascii_lowercase);
    let mut parts = text.trim_end_matches(|c: char| c.is_ascii_lowercase()).split('.').map(|n| n.parse().ok());
    let found = (parts.next()??, parts.next()??, parts.next()??, letter.unwrap_or('\0'));
    parts.next().is_none().then_some(found)
}

fn newest(titles: impl Iterator<Item = String>) -> Vec<String> {
    let mut titles: Vec<_> = titles.filter(|t| version(t).is_some()).collect();
    titles.sort_by_key(|t| std::cmp::Reverse(version(t)));
    titles.truncate(COUNT);
    titles
}

async fn query(client: &reqwest::Client, parameters: &[(&str, &str)]) -> Result<Value, String> {
    let common = [("action", "query"), ("format", "json"), ("formatversion", "2")];
    let request = client.get(API).query(&common).query(parameters);
    let response = request.send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    response.json().await.map_err(|e| e.to_string())
}

async fn download() -> Result<Value, String> {
    let client = reqwest::Client::builder().user_agent("poe2-asistan").timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
    let list = query(&client, &[("list", "allpages"), ("apprefix", "Version "), ("aplimit", "500")]).await?;
    let titles = newest(list["query"]["allpages"].as_array().into_iter().flatten().filter_map(|p| p["title"].as_str().map(str::to_owned)));
    if titles.is_empty() {
        return Err("sürüm listesi boş".into());
    }
    let found = query(&client, &[("prop", "revisions"), ("rvprop", "content"), ("rvslots", "main"), ("titles", &titles.join("|"))]).await?;
    let pages = found["query"]["pages"].as_array().ok_or("sayfa yok")?;
    let pages: Vec<Value> = titles.iter().filter_map(|title| {
        let page = pages.iter().find(|p| p["title"] == title.as_str())?;
        let content = page["revisions"][0]["slots"]["main"]["content"].as_str()?;
        Some(json!({ "title": title, "content": content }))
    }).collect();
    if pages.is_empty() { Err("sayfa yok".into()) } else { Ok(json!(pages)) }
}

pub async fn load(cache: &Path) -> Result<Value, String> {
    match download().await {
        Ok(pages) => {
            let _ = fs::write(cache, pages.to_string());
            Ok(json!({ "pages": pages, "offline": false }))
        }
        Err(error) => match fs::read(cache).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) {
            Some(pages) => Ok(json!({ "pages": pages, "offline": true })),
            None => Err(error),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_sorted_newest_first() {
        let titles = ["Version 0.5.10", "Version 1.0.0", "Version history", "Version 1.0.0c", "Version 0.5.9b", "Version 1.0.1", "Version 1.0"];
        assert_eq!(newest(titles.iter().map(|t| t.to_string())), ["Version 1.0.1", "Version 1.0.0c", "Version 1.0.0", "Version 0.5.10", "Version 0.5.9b"]);
    }

    /// Gerçek siteye bağlanır: cargo test live_patches -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_patches() {
        let cache = std::env::temp_dir().join("poe2-asistan-patches.json");
        let found = tauri::async_runtime::block_on(load(&cache)).unwrap();
        for page in found["pages"].as_array().unwrap() {
            println!("{} {}", page["title"], page["content"].as_str().unwrap().len());
        }
        assert_eq!(found["offline"], false);
        fs::remove_file(cache).unwrap();
    }
}
