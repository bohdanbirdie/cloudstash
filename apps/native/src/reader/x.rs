//! X posts for the opened link, read from X's embed endpoint (cdn.syndication.twimg.com), the one
//! X's own embedded posts use. It needs no key. A post is fetched the first time it's opened in a
//! run and kept in memory; nothing is saved. Counts (likes, views) are left out on purpose.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde_json::Value;

/// One post, ready to draw.
#[derive(Clone, Debug, Default)]
pub struct Post {
    pub url: String,
    pub author: Author,
    /// "Nov 21, 2026".
    pub date: String,
    /// The text as X shows it: links as their short form, entities decoded.
    pub text: String,
    /// Byte ranges of text that open an address: links, @mentions and #tags.
    pub links: Vec<(Range<usize>, String)>,
    /// X cut a long post short here; the rest is only on x.com.
    pub truncated: bool,
    pub media: Vec<Media>,
    pub card: Option<Card>,
    pub quote: Option<Box<Post>>,
}

#[derive(Clone, Debug, Default)]
pub struct Author {
    pub name: String,
    pub handle: String,
    pub avatar: Option<String>,
    pub verified: bool,
    /// The small picture of the organisation the account belongs to.
    pub badge: Option<String>,
}

impl Author {
    pub fn profile(&self) -> String {
        format!("https://x.com/{}", self.handle)
    }
}

#[derive(Clone, Debug)]
pub struct Media {
    /// The picture, or the video's first frame.
    pub image: String,
    pub size: (u32, u32),
    /// The video's best MP4, for videos and GIFs.
    pub video: Option<String>,
    /// A GIF: plays muted, looping.
    pub gif: bool,
}

impl Media {
    pub fn aspect(&self) -> f32 {
        if self.size.1 == 0 { 16.0 / 9.0 } else { self.size.0 as f32 / self.size.1 as f32 }
    }
}

/// The preview X draws for a link in the post.
#[derive(Clone, Debug)]
pub struct Card {
    pub url: String,
    pub domain: String,
    pub title: String,
    pub image: Option<(String, (u32, u32))>,
}

#[derive(Clone)]
pub enum Load {
    Loading,
    Failed,
    Ready(Arc<Post>),
}

#[derive(Default)]
struct Cache {
    posts: HashMap<String, Option<Arc<Post>>>,
    fetching: HashSet<String>,
}

fn cache() -> MutexGuard<'static, Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner())
}

static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Called when a post has been fetched, so the view builds again.
pub fn on_ready(wake: impl Fn() + Send + Sync + 'static) {
    let _ = WAKE.set(Box::new(wake));
}

/// The post's id when the address is one post on X.
pub fn post_id(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    let host = u.host_str()?.trim_start_matches("www.").trim_start_matches("mobile.");
    if !matches!(host, "x.com" | "twitter.com") {
        return None;
    }
    let mut parts = u.path_segments()?;
    parts.next().filter(|p| !p.is_empty())?;
    (parts.next()? == "status").then_some(())?;
    parts.next().filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).map(str::to_owned)
}

/// The post at the address, loading until it's fetched.
pub fn post(url: &str) -> Load {
    let Some(id) = post_id(url) else { return Load::Failed };
    let mut c = cache();
    match c.posts.get(&id) {
        Some(Some(p)) => return Load::Ready(Arc::clone(p)),
        Some(None) => return Load::Failed,
        None => {}
    }
    if c.fetching.insert(id.clone()) {
        std::thread::spawn(move || {
            let post = fetch(&id).map(Arc::new);
            let mut c = cache();
            c.fetching.remove(&id);
            c.posts.insert(id, post);
            drop(c);
            if let Some(w) = WAKE.get() {
                w();
            }
        });
    }
    Load::Loading
}

/// The token the endpoint checks, derived from the id as X's embed script does.
fn token(id: &str) -> String {
    let n = id.parse::<f64>().unwrap_or(0.0) / 1e15 * std::f64::consts::PI;
    let mut s = radix36(n);
    s.retain(|c| c != '.');
    s.trim_matches('0').replace("0", "")
}

/// The number in base 36 as JavaScript's toString(36) writes it: as few fraction digits as tell
/// it apart from its neighbours (V8's DoubleToRadixCString).
fn radix36(n: f64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut int = n.trunc();
    let mut fraction = n - int;
    let mut delta = (0.5 * (f64::from_bits(n.to_bits() + 1) - n)).max(f64::from_bits(1));
    let mut frac_digits: Vec<u8> = Vec::new();
    if fraction >= delta {
        loop {
            fraction *= 36.0;
            delta *= 36.0;
            let digit = fraction.trunc() as u8;
            frac_digits.push(digit);
            fraction -= f64::from(digit);
            if (fraction > 0.5 || (fraction == 0.5 && digit & 1 == 1)) && fraction + delta > 1.0 {
                loop {
                    let Some(last) = frac_digits.last_mut() else {
                        int += 1.0;
                        break;
                    };
                    if *last + 1 < 36 {
                        *last += 1;
                        break;
                    }
                    frac_digits.pop();
                }
                break;
            }
            if fraction < delta {
                break;
            }
        }
    }
    let mut whole = Vec::new();
    let mut i = int as u64;
    loop {
        whole.push(DIGITS[(i % 36) as usize]);
        i /= 36;
        if i == 0 {
            break;
        }
    }
    whole.reverse();
    let mut out = String::from_utf8(whole).unwrap_or_default();
    if !frac_digits.is_empty() {
        out.push('.');
        out.extend(frac_digits.iter().map(|d| DIGITS[*d as usize] as char));
    }
    out
}

fn fetch(id: &str) -> Option<Post> {
    let url = format!("https://cdn.syndication.twimg.com/tweet-result?id={id}&token={}&lang=en", token(id));
    let json: Value = match ureq::get(&url).timeout(std::time::Duration::from_secs(15)).call() {
        Ok(r) => r.into_json().ok()?,
        Err(e) => {
            eprintln!("x post {id}: {e}");
            return None;
        }
    };
    if json.get("__typename").and_then(Value::as_str) == Some("TweetTombstone") {
        eprintln!("x post {id}: unavailable");
        return None;
    }
    parse(&json, true)
}

fn parse(j: &Value, with_quote: bool) -> Option<Post> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let id = s(j, "id_str")?;
    let user = j.get("user")?;
    let author = Author {
        name: s(user, "name").unwrap_or_default(),
        handle: s(user, "screen_name").unwrap_or_default(),
        avatar: s(user, "profile_image_url_https").map(|a| a.replace("_normal.", "_200x200.")),
        verified: user.get("is_blue_verified").and_then(Value::as_bool).unwrap_or(false)
            || user.get("verified").and_then(Value::as_bool).unwrap_or(false),
        badge: user.pointer("/highlighted_label/badge/url").and_then(Value::as_str).map(str::to_owned),
    };
    let (text, links, truncated) = body(j);
    let media = j
        .get("mediaDetails")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let image = s(m, "media_url_https")?;
            let size = (
                m.pointer("/original_info/width").and_then(Value::as_u64).unwrap_or(0) as u32,
                m.pointer("/original_info/height").and_then(Value::as_u64).unwrap_or(0) as u32,
            );
            let video = m
                .pointer("/video_info/variants")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|v| v.get("content_type").and_then(Value::as_str) == Some("video/mp4"))
                .max_by_key(|v| v.get("bitrate").and_then(Value::as_u64).unwrap_or(0))
                .and_then(|v| s(v, "url"));
            let gif = m.get("type").and_then(Value::as_str) == Some("animated_gif");
            Some(Media { image: format!("{image}?name=large"), size, video, gif })
        })
        .collect();
    let card = j.get("card").and_then(|c| card(c, j));
    let quote = with_quote.then(|| j.get("quoted_tweet").and_then(|q| parse(q, false))).flatten().map(Box::new);
    Some(Post {
        url: format!("https://x.com/{}/status/{id}", author.handle),
        date: s(j, "created_at").map(|d| date(&d)).unwrap_or_default(),
        author,
        text,
        links,
        truncated,
        media,
        card,
        quote,
    })
}

/// The shown text with its links, from the post's text, its display range and its entities, whose
/// offsets count characters.
fn body(j: &Value) -> (String, Vec<(Range<usize>, String)>, bool) {
    let raw: Vec<char> = j.get("text").and_then(Value::as_str).unwrap_or_default().chars().collect();
    let range = j.get("display_text_range").and_then(Value::as_array);
    let at = |i: usize| range.and_then(|r| r.get(i)).and_then(Value::as_u64).map(|v| v as usize);
    let (from, to) = (at(0).unwrap_or(0), at(1).unwrap_or(raw.len()).min(raw.len()));
    let mut marks: Vec<(usize, usize, String, String)> = Vec::new();
    let ents = j.get("entities");
    let list = |k: &str| ents.and_then(|e| e.get(k)).and_then(Value::as_array).cloned().unwrap_or_default();
    let span = |e: &Value| {
        let i = e.get("indices")?.as_array()?;
        Some((i.first()?.as_u64()? as usize, i.get(1)?.as_u64()? as usize))
    };
    for e in list("urls") {
        if let (Some((a, b)), Some(show), Some(href)) =
            (span(&e), e.get("display_url").and_then(Value::as_str), e.get("expanded_url").and_then(Value::as_str))
        {
            marks.push((a, b, show.to_owned(), href.to_owned()));
        }
    }
    for e in list("user_mentions") {
        if let (Some((a, b)), Some(name)) = (span(&e), e.get("screen_name").and_then(Value::as_str)) {
            marks.push((a, b, format!("@{name}"), format!("https://x.com/{name}")));
        }
    }
    for e in list("hashtags") {
        if let (Some((a, b)), Some(tag)) = (span(&e), e.get("text").and_then(Value::as_str)) {
            marks.push((a, b, format!("#{tag}"), format!("https://x.com/hashtag/{tag}")));
        }
    }
    marks.retain(|m| m.0 >= from && m.1 <= to && m.0 < m.1);
    marks.sort_by_key(|m| m.0);
    let (mut text, mut links, mut i) = (String::new(), Vec::new(), from);
    for (a, b, show, href) in marks {
        if a < i {
            continue;
        }
        text.push_str(&decode(&raw[i..a].iter().collect::<String>()));
        let start = text.len();
        text.push_str(&show);
        links.push((start..text.len(), href));
        i = b;
    }
    text.push_str(&decode(&raw[i..to].iter().collect::<String>()));
    let truncated = j.get("note_tweet").is_some();
    (text.trim_end().to_owned(), links, truncated)
}

fn decode(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

fn card(c: &Value, j: &Value) -> Option<Card> {
    let b = c.get("binding_values")?;
    let sv = |k: &str| b.pointer(&format!("/{k}/string_value")).and_then(Value::as_str).map(str::to_owned);
    let short = c.get("url").and_then(Value::as_str)?;
    let url = j
        .pointer("/entities/urls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|u| u.get("url").and_then(Value::as_str) == Some(short))
        .and_then(|u| u.get("expanded_url").and_then(Value::as_str))
        .unwrap_or(short)
        .to_owned();
    let image = ["photo_image_full_size_large", "summary_photo_image_large", "thumbnail_image_large", "thumbnail_image"]
        .iter()
        .find_map(|k| b.pointer(&format!("/{k}/image_value")))
        .and_then(|v| {
            let u = v.get("url")?.as_str()?.to_owned();
            Some((u, (v.get("width")?.as_u64()? as u32, v.get("height")?.as_u64()? as u32)))
        });
    Some(Card { url, domain: sv("vanity_url").or_else(|| sv("domain")).unwrap_or_default(), title: sv("title")?, image })
}

/// "2026-04-12T12:43:39.000Z" as "Apr 12, 2026".
fn date(iso: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut p = iso.get(..10).unwrap_or_default().split('-').filter_map(|x| x.parse::<usize>().ok());
    match (p.next(), p.next(), p.next()) {
        (Some(y), Some(m), Some(d)) if (1..=12).contains(&m) => format!("{} {d}, {y}", MONTHS[m - 1]),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_matches_the_embed_script() {
        for id in ["2043309070489399689", "2015906559080202491", "2016171446200869171", "20", "1978500458168664173"] {
            assert_eq!(token(id), token_js(id), "{id}");
        }
    }

    fn token_js(id: &str) -> String {
        let out = std::process::Command::new("node")
            .arg("-e")
            .arg(format!("console.log(((Number('{id}')/1e15)*Math.PI).toString(36).replace(/(0+|\\.)/g,''))"))
            .output()
            .expect("node");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    #[test]
    #[ignore = "fetches from X"]
    fn fetches_posts() {
        for id in ["2043309070489399689", "2015906559080202491", "2016171446200869171", "2015883857489522876"] {
            let p = fetch(id).expect(id);
            println!(
                "{} @{} {} | {:?} | media {} card {} quote {} cut {}",
                p.author.name,
                p.author.handle,
                p.date,
                p.text,
                p.media.len(),
                p.card.is_some(),
                p.quote.is_some(),
                p.truncated
            );
            for (r, href) in &p.links {
                println!("  {:?} -> {href}", &p.text[r.clone()]);
            }
        }
    }
}
