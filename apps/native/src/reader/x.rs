//! X posts for the opened link, read from X's embed endpoint (cdn.syndication.twimg.com), the one
//! X's own embedded posts use. It needs no key. That endpoint cuts a post longer than 280
//! characters and gives only the first lines of an X article, so for those the whole text comes
//! from FixTweet's API (api.fxtwitter.com), which reads it from X; when that fails the cut text
//! ends in "…". A post is fetched the first time it's opened in a run and kept in memory; nothing
//! is saved. Counts (likes, views) are left out on purpose.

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
    pub media: Vec<Media>,
    pub card: Option<Card>,
    pub quote: Option<Box<Post>>,
    /// The X article the post shares, which stands in for the link to it.
    pub article: Option<Article>,
}

/// An X article: its cover, its title and what it says, block by block.
#[derive(Clone, Debug, Default)]
pub struct Article {
    pub title: String,
    pub cover: Option<(String, (u32, u32))>,
    /// The whole article, or only its first lines, ending in "…", when that's all X gave.
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug)]
pub enum Block {
    Text { kind: Kind, text: String, marks: Vec<(Range<usize>, Mark)> },
    Picture(String, (u32, u32)),
    Code(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Paragraph,
    Heading,
    Subheading,
    Quote,
    Bullet,
    Numbered(usize),
}

/// How a byte range of a text block is set.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Bold,
    Italic,
    Link(String),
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
    let mut post = parse(&json, true)?;
    let long = json.get("note_tweet").is_some();
    if long || post.article.is_some() {
        if let Some(fx) = fx(id) {
            if long && let Some((text, links)) = fx.get("raw_text").and_then(fx_text) {
                post.text = text;
                post.links = links;
            }
            if let Some(article) = fx.get("article").and_then(fx_article) {
                post.article = Some(article);
            }
        }
    }
    Some(post)
}

/// The post as FixTweet's API has it, with a long post's whole text and an article's body.
fn fx(id: &str) -> Option<Value> {
    let url = format!("https://api.fxtwitter.com/status/{id}");
    match ureq::get(&url).timeout(std::time::Duration::from_secs(15)).call() {
        Ok(r) => r.into_json::<Value>().ok()?.get("tweet").cloned(),
        Err(e) => {
            eprintln!("x post {id} from fxtwitter: {e}");
            None
        }
    }
}

/// A long post's whole text with its links, from FixTweet's `raw_text`. Its facets' offsets
/// count the cut text's characters, not this one's, so each is found by what it says instead.
fn fx_text(raw: &Value) -> Option<(String, Vec<(Range<usize>, String)>)> {
    let src = raw.get("text")?.as_str()?;
    let mut facets: Vec<&Value> = raw.get("facets").and_then(Value::as_array).into_iter().flatten().collect();
    facets.sort_by_key(|f| f.pointer("/indices/0").and_then(Value::as_u64).unwrap_or(0));
    let (mut text, mut links, mut at) = (String::new(), Vec::new(), 0);
    for f in facets {
        let s = |k: &str| f.get(k).and_then(Value::as_str);
        let Some(original) = s("original") else { continue };
        let (find, show, href) = match s("type") {
            Some("mention") => (format!("@{original}"), format!("@{original}"), format!("https://x.com/{original}")),
            Some("hashtag") => {
                let tag = original.trim_start_matches('#');
                (format!("#{tag}"), format!("#{tag}"), format!("https://x.com/hashtag/{tag}"))
            }
            Some("url") => match (s("display"), s("replacement")) {
                (_, Some(href)) if href.contains("/i/article/") => (original.to_owned(), String::new(), String::new()),
                (Some(show), Some(href)) => (original.to_owned(), show.to_owned(), href.to_owned()),
                _ => continue,
            },
            _ => continue,
        };
        let Some(found) = src[at..].find(&find).map(|i| at + i) else { continue };
        text.push_str(&src[at..found]);
        if !show.is_empty() {
            let start = text.len();
            text.push_str(&show);
            links.push((start..text.len(), href));
        }
        at = found + find.len();
    }
    text.push_str(&src[at..]);
    let text = text.trim_end().to_owned();
    (!text.is_empty()).then_some((text, links))
}

/// The picture X's media entries describe.
fn media_info(m: &Value) -> Option<(String, (u32, u32))> {
    let info = m.get("media_info")?;
    let n = |k: &str| info.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
    Some((info.get("original_img_url")?.as_str()?.to_owned(), (n("original_img_width"), n("original_img_height"))))
}

/// An article's first lines, as X's embed endpoint gives them.
fn article_preview(a: &Value) -> Option<Article> {
    let title = a.get("title")?.as_str()?.to_owned();
    let preview = a.get("preview_text").and_then(Value::as_str).map(str::trim).unwrap_or_default();
    let blocks =
        (!preview.is_empty()).then(|| Block::Text { kind: Kind::Paragraph, text: format!("{preview}…"), marks: Vec::new() }).into_iter().collect();
    Some(Article { title, cover: a.get("cover_media").and_then(media_info), blocks })
}

/// A whole article from FixTweet: its blocks as X's editor (Draft.js) keeps them, whose offsets
/// count UTF-16 units, with pictures and code blocks in entities of their own.
fn fx_article(a: &Value) -> Option<Article> {
    let mut article = article_preview(a)?;
    let content = a.get("content")?;
    let entities: HashMap<String, &Value> = match content.get("entityMap") {
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(|e| Some((e.get("key").map(|k| k.as_str().map_or_else(|| k.to_string(), str::to_owned))?, e.get("value")?)))
            .collect(),
        Some(Value::Object(map)) => map.iter().map(|(k, v)| (k.clone(), v)).collect(),
        _ => HashMap::new(),
    };
    let entity = |r: &Value| {
        let key = r.get("key")?;
        entities.get(&key.as_str().map_or_else(|| key.to_string(), str::to_owned)).copied()
    };
    let pictures: HashMap<&str, (String, (u32, u32))> = a
        .get("media_entities")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| Some((m.get("media_id")?.as_str()?, media_info(m)?)))
        .collect();
    let mut blocks = Vec::new();
    let mut number = 0;
    for b in content.get("blocks")?.as_array()? {
        let text = b.get("text").and_then(Value::as_str).unwrap_or_default();
        let ranges = |k: &str| b.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        let kind = b.get("type").and_then(Value::as_str).unwrap_or_default();
        number = if kind == "ordered-list-item" { number + 1 } else { 0 };
        let kind = match kind {
            "header-one" | "header-two" => Kind::Heading,
            "header-three" | "header-four" | "header-five" | "header-six" => Kind::Subheading,
            "blockquote" => Kind::Quote,
            "unordered-list-item" => Kind::Bullet,
            "ordered-list-item" => Kind::Numbered(number),
            "code-block" => {
                blocks.push(Block::Code(text.to_owned()));
                continue;
            }
            "atomic" => {
                for e in ranges("entityRanges").iter().filter_map(entity) {
                    let data = e.get("data");
                    match e.get("type").and_then(Value::as_str) {
                        Some("MEDIA") => {
                            blocks.extend(data.and_then(|d| d.get("mediaItems")).and_then(Value::as_array).into_iter().flatten().filter_map(|m| {
                                let (url, size) = pictures.get(m.get("mediaId")?.as_str()?)?.clone();
                                Some(Block::Picture(url, size))
                            }))
                        }
                        Some("MARKDOWN") => {
                            if let Some(code) = data.and_then(|d| d.get("markdown")).and_then(Value::as_str).and_then(fenced) {
                                blocks.push(Block::Code(code));
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            _ => Kind::Paragraph,
        };
        if text.trim().is_empty() {
            continue;
        }
        let byte = |units: u64| {
            let mut seen = 0;
            text.char_indices()
                .find(|(_, c)| {
                    let past = seen >= units;
                    seen += c.len_utf16() as u64;
                    past
                })
                .map_or(text.len(), |(i, _)| i)
        };
        let span = |r: &Value| {
            let (from, len) = (r.get("offset")?.as_u64()?, r.get("length")?.as_u64()?);
            Some(byte(from)..byte(from + len))
        };
        let mut marks = Vec::new();
        for r in ranges("inlineStyleRanges") {
            let mark = match r.get("style").and_then(Value::as_str) {
                Some("Bold" | "BOLD") => Mark::Bold,
                Some("Italic" | "ITALIC") => Mark::Italic,
                _ => continue,
            };
            marks.extend(span(&r).map(|s| (s, mark)));
        }
        for r in ranges("entityRanges") {
            let url = entity(&r).and_then(|e| e.pointer("/data/url")).and_then(Value::as_str);
            if let (Some(s), Some(url)) = (span(&r), url) {
                marks.push((s, Mark::Link(url.to_owned())));
            }
        }
        blocks.push(Block::Text { kind, text: text.to_owned(), marks });
    }
    if !blocks.is_empty() {
        article.blocks = blocks;
    }
    Some(article)
}

/// A code block's code, out of its Markdown fence.
fn fenced(markdown: &str) -> Option<String> {
    let body = markdown.trim().strip_prefix("```")?;
    let body = body.split_once('\n').map_or("", |(_, rest)| rest);
    let code = body.trim_end().strip_suffix("```").unwrap_or(body).trim_end_matches('\n');
    (!code.trim().is_empty()).then(|| code.to_owned())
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
    let (text, links) = body(j);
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
        media,
        card,
        quote,
        article: j.get("article").and_then(article_preview),
    })
}

/// The shown text with its links, from the post's text, its display range and its entities, whose
/// offsets count characters. A link to an X article is left out: the article shows instead. A
/// long post, which this endpoint cuts, ends in "…".
fn body(j: &Value) -> (String, Vec<(Range<usize>, String)>) {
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
            let article = href.contains("/i/article/");
            marks.push((a, b, if article { String::new() } else { show.to_owned() }, href.to_owned()));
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
        if !show.is_empty() {
            let start = text.len();
            text.push_str(&show);
            links.push((start..text.len(), href));
        }
        i = b;
    }
    text.push_str(&decode(&raw[i..to].iter().collect::<String>()));
    let mut text = text.trim_end().to_owned();
    if j.get("note_tweet").is_some() && !text.is_empty() {
        text.push('…');
    }
    (text, links)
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
    fn a_long_posts_whole_text_finds_its_links_by_what_they_say() {
        let raw = serde_json::json!({
            "text": "flex: \n\n@Cloudflare made a single https://t.co/K.writeDataPoint() call 🙌 #infra\n\n@dok2001 far.",
            "facets": [
                {"type": "mention", "indices": [8, 19], "original": "Cloudflare"},
                {"type": "url", "indices": [35, 58], "original": "https://t.co/K", "replacement": "http://env.ANALYTICS", "display": "env.ANALYTICS"},
                {"type": "media", "indices": [279, 302], "original": "https://t.co/M", "display": "pic.x.com/M"},
                {"type": "hashtag", "indices": [80, 86], "original": "infra"},
                {"type": "mention", "indices": [300, 308], "original": "dok2001"}
            ]
        });
        let (text, links) = fx_text(&raw).unwrap();
        assert_eq!(text, "flex: \n\n@Cloudflare made a single env.ANALYTICS.writeDataPoint() call 🙌 #infra\n\n@dok2001 far.");
        let shown: Vec<(&str, &str)> = links.iter().map(|(r, href)| (&text[r.clone()], href.as_str())).collect();
        assert_eq!(
            shown,
            [
                ("@Cloudflare", "https://x.com/Cloudflare"),
                ("env.ANALYTICS", "http://env.ANALYTICS"),
                ("#infra", "https://x.com/hashtag/infra"),
                ("@dok2001", "https://x.com/dok2001")
            ]
        );
    }

    #[test]
    fn an_article_reads_its_blocks_pictures_and_code() {
        let a = serde_json::json!({
            "title": "Mac mini",
            "preview_text": "I have a Mac mini",
            "cover_media": {"media_info": {"original_img_url": "https://pbs.twimg.com/c.jpg", "original_img_width": 2048, "original_img_height": 819}},
            "media_entities": [{"media_id": "7", "media_info": {"original_img_url": "https://pbs.twimg.com/p.jpg", "original_img_width": 4, "original_img_height": 3}}],
            "content": {
                "blocks": [
                    {"type": "unstyled", "text": "🙂 Voxl is bold", "entityRanges": [{"key": 0, "offset": 3, "length": 4}], "inlineStyleRanges": [{"style": "Bold", "offset": 11, "length": 4}]},
                    {"type": "header-two", "text": "Stack", "entityRanges": [], "inlineStyleRanges": []},
                    {"type": "ordered-list-item", "text": "one", "entityRanges": [], "inlineStyleRanges": []},
                    {"type": "ordered-list-item", "text": "two", "entityRanges": [], "inlineStyleRanges": []},
                    {"type": "atomic", "text": " ", "entityRanges": [{"key": 1, "offset": 0, "length": 1}], "inlineStyleRanges": []},
                    {"type": "atomic", "text": " ", "entityRanges": [{"key": 2, "offset": 0, "length": 1}], "inlineStyleRanges": []},
                    {"type": "unstyled", "text": "", "entityRanges": [], "inlineStyleRanges": []}
                ],
                "entityMap": [
                    {"key": "0", "value": {"type": "LINK", "data": {"url": "https://github.com/tembo/voxl"}}},
                    {"key": "1", "value": {"type": "MEDIA", "data": {"mediaItems": [{"mediaId": "7"}]}}},
                    {"key": "2", "value": {"type": "MARKDOWN", "data": {"markdown": "```bash\ningress:\n  - service: x\n```"}}}
                ]
            }
        });
        let article = fx_article(&a).unwrap();
        assert_eq!(article.title, "Mac mini");
        assert_eq!(article.cover, Some(("https://pbs.twimg.com/c.jpg".to_owned(), (2048, 819))));
        let Block::Text { kind, text, marks } = &article.blocks[0] else { panic!("{:?}", article.blocks[0]) };
        assert_eq!(*kind, Kind::Paragraph);
        let marked: Vec<(&str, &Mark)> = marks.iter().map(|(r, m)| (&text[r.clone()], m)).collect();
        assert_eq!(marked, [("bold", &Mark::Bold), ("Voxl", &Mark::Link("https://github.com/tembo/voxl".to_owned()))]);
        assert!(matches!(&article.blocks[1], Block::Text { kind: Kind::Heading, .. }));
        assert!(matches!(&article.blocks[2], Block::Text { kind: Kind::Numbered(1), .. }));
        assert!(matches!(&article.blocks[3], Block::Text { kind: Kind::Numbered(2), .. }));
        assert!(matches!(&article.blocks[4], Block::Picture(url, (4, 3)) if url == "https://pbs.twimg.com/p.jpg"));
        assert!(matches!(&article.blocks[5], Block::Code(code) if code == "ingress:\n  - service: x"));
        assert_eq!(article.blocks.len(), 6);
    }

    #[test]
    #[ignore = "fetches from X"]
    fn fetches_posts() {
        for id in
            ["2043309070489399689", "2015906559080202491", "2016171446200869171", "2015883857489522876", "2126687424298549737", "2125497091518587270"]
        {
            let p = fetch(id).expect(id);
            println!(
                "{} @{} {} | {:?} | media {} card {} quote {} article {:?}",
                p.author.name,
                p.author.handle,
                p.date,
                p.text,
                p.media.len(),
                p.card.is_some(),
                p.quote.is_some(),
                p.article.as_ref().map(|a| (&a.title, a.blocks.len()))
            );
            for (r, href) in &p.links {
                println!("  {:?} -> {href}", &p.text[r.clone()]);
            }
        }
    }
}
