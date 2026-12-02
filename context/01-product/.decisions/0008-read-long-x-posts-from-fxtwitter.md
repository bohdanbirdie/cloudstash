# Read long X posts and X articles from FixTweet

Status: accepted

## Context

The reader page reads X posts from X's embed endpoint
(`cdn.syndication.twimg.com/tweet-result`, decision 0006). For a post longer
than 280 characters that endpoint returns only the first 280, cut mid-word,
and a `note_tweet` field that holds only an id. The page then showed the cut
text and a "Read the whole post on X" link. The maintainer found the link
silly, and it showed on short-looking posts: one saved post was 307
characters, and the cut fell at "I've seen so". For a post that shares an X
article the endpoint gives the title, the cover and about 200 characters of
preview, so the page showed only a bare `x.com/i/article/…` link.

## Evidence and Argument

- 128 of the 753 X posts in the maintainer's test library are long posts like
  this.
- X itself gives the whole text only through its paid API or to a signed-in
  session. Its oEmbed endpoint returned nothing for a long post.
- FixTweet (`api.fxtwitter.com/status/<id>`) is a free, open-source service
  that reads posts from X for link previews. It needs no key. It returns a
  long post's whole text (`raw_text`) and an article's body as Draft.js
  blocks, with its pictures and code blocks in entities.
- Its facets' offsets count the cut text's characters, not the whole text's,
  so the adapter finds each link by what it says instead.
- Like the embed endpoint, the request carries only the post's id, so no
  library content goes to a processor (CS-R17). FixTweet does see the post id
  and the Mac's address.

## Options

| Option                                  | Tradeoff                                                                       |
| --------------------------------------- | ------------------------------------------------------------------------------ |
| Keep the cut text with a link to X      | No new service, but the post reads unfinished and the link is noise.           |
| Cut text ending in "…", article preview | No new service, but long posts and articles stay unreadable in the app.        |
| Whole text and articles from FixTweet   | Full posts and articles, but it depends on a free service X does not run.      |
| X's paid API                            | Official, but needs a developer account, keys and money for a reading feature. |

## Decision

The X adapter asks FixTweet only for a post the embed endpoint marks long or
that shares an article, and takes from it only the text and the article; the
rest of the post still comes from X's embed endpoint. When FixTweet fails the
page shows the cut text ending in "…" and the article's title, cover and
preview. There is no "Read the whole post on X" link. Nothing read is saved,
as before.
