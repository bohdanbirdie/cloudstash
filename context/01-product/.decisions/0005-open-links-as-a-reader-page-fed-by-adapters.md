# Open links as a reader page fed by adapters

Status: accepted

## Context

The Mac app's opened link showed a margin with the picture, facts and
placeholder actions beside the page's description. The maintainer wanted X
posts, most of the library, to read well there, and then asked what an opened
link is for at all: to skim, read and copy the original without leaving the
app, with the browser one step away. It has to stay minimal and feel like the
rest of the app.

## Evidence and Argument

- In the maintainer's test library 756 of 931 links are X posts and 47 are
  Instagram posts; articles, docs and repositories are the rest.
- X serves a post's author, text, media, link preview and quoted post as JSON
  from the endpoint its own embedded posts use
  (`cdn.syndication.twimg.com/tweet-result`), without a key. Rendering X's
  page in a web view or scraping it (the `xeet` tool was tried first) needs a
  browser engine or a signed-in session.
- The request carries only the post's id, as loading the link's picture or
  favicon already does, so no library content goes to a processor (CS-R17).
- The endpoint is undocumented: it can change, and it cuts long posts at about
  280 characters. The page then falls back to the plain page or offers the
  post on x.com.
- The maintainer compared layouts in HTML prototypes
  (`local/prototypes/CLOU-24-x-previews`): a details column behind a line or
  on a card read as boxes; details inside the page pushed an X post down; a
  column set apart by space alone, with static rows first, was the balanced
  one.
- A photo row that scrolled sideways was cut at the column's edge; tiling the
  photos inside the column, as X does, never overflows.
- Stepping between links animated the details column's rows into each other,
  which the maintainer found confusing; back and forward arrows had no real
  history behind them.

## Options

| Option                                            | Tradeoff                                                                     |
| ------------------------------------------------- | ---------------------------------------------------------------------------- |
| Render the original in a web view                 | Exact, but a browser inside the app, each site's own chrome, no shared look.  |
| One reader page, per-kind adapters feeding it     | One look for every link; each kind of page needs an adapter to read well.    |
| Keep the margin layout and special-case X in it   | Smallest change, but the overflow and the unused width stay.                 |

## Decision

An opened link is a reader page: one centred column for the original and a
details column for what the library holds, kept current in the product spec's
Opened Link section. `apps/native/src/reader` holds the adapters, which turn a
link's address into something the page can lay out: `x` reads X posts from
X's embed endpoint, and a link no adapter reads shows from its saved facts. A
new kind of page is a new adapter module and a variant of `Reading`;
`shell/reader` draws each variant. Adapters fetch on open and keep results in
memory only; where read content is stored, if anywhere, is left open. Links
swap without motion, and the toolbar keeps a single way back to the list.
