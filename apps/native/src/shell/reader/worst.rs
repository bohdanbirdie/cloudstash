//! Worst-case links for the reader page, in Cloudstash Dev only: a switch at the foot of the
//! opened link swaps the real link for one whose every value is the hardest a real link could
//! have (long, short, missing, in another script), so what breaks shows before a real link breaks
//! it. The values enter where real ones do, as a `LinkItem` and a `Reading`.

use std::sync::Arc;

use rune::{Cursor, El, row, text};

use crate::State;
use crate::livestore::library::LinkItem;
use crate::reader::Reading;
use crate::reader::x::{Author, Card, Media, Post};
use crate::shell::{Look, font, now_ms};

const CASES: [&str; 6] = ["Real", "Worst post", "Worst page", "Bare post", "Bare page", "Loading"];

/// The worst post's video, which never loads.
pub const VIDEO: &str = "https://video.example.test/clip.mp4";
/// A picture that never loads.
const MISSING: &str = "https://images.example.test/missing.png";
const LONG_URL: &str = "https://example.com/workspaces/acme/projects/q3-launch/docs/9f8e7d6c5b4a?tab=comments&filter=unresolved";

fn picture(w: u32, h: u32) -> Media {
    Media { image: format!("https://placehold.co/{w}x{h}.png"), size: (w, h), video: None, gif: false }
}

/// `text` with every one of `linked` that it holds made a link.
fn linked(text: &str, linked: &[&str]) -> Vec<(std::ops::Range<usize>, String)> {
    linked.iter().filter_map(|part| text.find(part).map(|at| (at..at + part.len(), LONG_URL.to_owned()))).collect()
}

fn worst_post() -> Post {
    let text = format!(
        "Shipping Benachrichtigungseinstellungen today 🦊👩🏽‍💻\n\nDocs: {LONG_URL}\n\n王秀英 said: نور الهدى عبد الرحمن <script>alert(1)</script> &amp; **bold**\n\n@thisisaverylongusernamethatisallowed #customer-feedback-from-enterprise-onboarding"
    );
    let quote_text = "Seán O'Brien-Ó Súilleabháin asked for the Q3 Board Deck — FINAL (revised) v12 [approved by legal].pdf, so here it is, with IMG_20250914_183022_HDR_portrait_edited_edited.HEIC attached.";
    Post {
        url: LONG_URL.to_owned(),
        author: Author {
            name: "Aleksandra Wiśniewska-Kowalczyk 🦊 (building in public)".to_owned(),
            handle: "aleksandra_w_k_".to_owned(),
            avatar: Some(MISSING.to_owned()),
            verified: true,
            badge: Some(MISSING.to_owned()),
        },
        date: "Dec 31, 2025".to_owned(),
        links: linked(&text, &[LONG_URL, "@thisisaverylongusernamethatisallowed", "#customer-feedback-from-enterprise-onboarding"]),
        text,
        truncated: true,
        media: vec![
            picture(4000, 200),
            picture(200, 4000),
            Media { image: MISSING.to_owned(), size: (0, 0), video: None, gif: false },
            Media { video: Some(VIDEO.to_owned()), ..picture(1280, 720) },
        ],
        card: None,
        quote: Some(Box::new(Post {
            url: LONG_URL.to_owned(),
            author: Author {
                name: "Christopher Alexander Montgomery III, Senior Product Design".to_owned(),
                handle: "montgomery_iii_".to_owned(),
                avatar: None,
                verified: true,
                badge: None,
            },
            date: "Sep 30, 2025".to_owned(),
            text: quote_text.to_owned(),
            media: vec![picture(200, 4000)],
            ..Post::default()
        })),
    }
}

fn bare_post() -> Post {
    Post {
        url: "https://x.com/a/status/1".to_owned(),
        author: Author { name: "J".to_owned(), handle: "a".to_owned(), ..Author::default() },
        card: Some(Card {
            url: LONG_URL.to_owned(),
            domain: "docs.internal.platform.engineering.northwind-industries-holdings.example.com".to_owned(),
            title: "Paramètres de confidentialité et de sécurité: Benachrichtigungseinstellungen für alle Arbeitsbereiche und Projekte".to_owned(),
            image: Some((MISSING.to_owned(), (0, 0))),
        }),
        ..Post::default()
    }
}

/// The link and what it reads as for the chosen case; None for the real link.
pub fn case(at: usize, real: &LinkItem) -> Option<(LinkItem, Reading)> {
    let link = |title: &str, domain: &str| LinkItem {
        title: title.to_owned(),
        url: LONG_URL.to_owned(),
        domain: domain.to_owned(),
        image: None,
        favicon: None,
        description: None,
        summary: None,
        tags: Vec::new(),
        ..real.clone()
    };
    let long_domain = "docs.internal.platform.engineering.northwind-industries-holdings.example.com";
    let summary = "Aleksandra Wiśniewska-Kowalczyk announces Benachrichtigungseinstellungen, a notification settings overhaul. ".repeat(9);
    let tags = [
        "design",
        "frontend",
        "q3",
        "urgent",
        "needs-review",
        "a",
        "local-first-sync",
        "customer-feedbac",
        "王秀英",
        "edge-platforms",
        "typography",
        "ai",
    ];
    Some(match at {
        1 => (
            LinkItem {
                summary: Some(summary),
                tags: tags.map(str::to_owned).to_vec(),
                created_at: now_ms(),
                ..link("Aleksandra Wiśniewska-Kowalczyk 🦊 (building in public): Shipping Benachrichtigungseinstellungen today\n\nDocs: https://example.com/workspaces/acme", "x.com")
            },
            Reading::Post(Arc::new(worst_post())),
        ),
        2 => (
            LinkItem {
                image: Some(MISSING.to_owned()),
                description: Some("A 2,000-character description pasted from the page, with an unbreakable address in it: https://example.com/workspaces/acme/projects/q3-launch/docs/9f8e7d6c5b4a. ".repeat(13)),
                summary: Some("Short.".to_owned()),
                tags: vec!["customer-feedbac".to_owned()],
                created_at: 0,
                ..link(
                    "docs.internal.platform.engineering.northwind-industries-holdings.example.com/workspaces/acme/projects/q3-launch/docs/9f8e7d6c5b4a/IMG_20250914_183022_HDR_portrait_edited_edited.HEIC",
                    long_domain,
                )
            },
            Reading::Page,
        ),
        3 => (LinkItem { created_at: now_ms() - 86_400_000, ..link("J", "x.com") }, Reading::Post(Arc::new(bare_post()))),
        4 => (link("a.test", "a.test"), Reading::Page),
        5 => (link("Loading", long_domain), Reading::Loading),
        _ => return None,
    })
}

/// The switch between the real link and the worst cases, at the foot of the opened link.
pub fn switch(at: usize, l: &Look) -> El {
    let cases = CASES.iter().enumerate().fold(row().padding(2.0).gap(2.0).radius(9.0).fill(l.tile).border(1.0, l.line2), |cases, (i, name)| {
        let on = i == at;
        let case = row()
            .key(format!("worst-{i}"))
            .role("button")
            .label((*name).to_owned())
            .h(24.0)
            .px(9.0)
            .center()
            .radius(7.0)
            .cursor(Cursor::Pointer)
            .child(text(*name).font(font(12.0, if on { 500.0 } else { 400.0 })).color(if on { l.fg } else { l.fg2 }))
            .on_press_tx(move |s: &mut State, tx: &mut rune::Tx| {
                tx.instant();
                s.fixture = i;
            });
        cases.child(if on { case.fill(l.active) } else { case.hover(l.hover) })
    });
    row().key("worst-switch").pin(Some(0.0), None, Some(0.0), Some(14.0)).center().child(cases)
}
