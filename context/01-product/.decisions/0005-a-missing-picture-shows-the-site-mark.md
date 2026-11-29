# A missing picture shows the site's mark

Status: accepted

## Context

About one saved link in six has no picture to show: in the maintainer's test
library 55 of 931 links have none, and about one in nine of the rest fail to
load (missing, blocked by X and Instagram, or not a picture). The Mac app drew a
link without a picture as its title on a grey tile, and a picture that failed as
an empty grey box that never changed. Because the state is common and often
fills a whole row, the stand-in has to be quiet.

## Evidence and Argument

- An HTML mock with the test library's real links compared four stand-ins in
  every place the app draws a picture, a whole screen of them included.
- A bare tile looks like a picture still loading. A picture glyph repeated
  across a row reads as an error. The title repeats the words printed right
  under the picture.
- The site's icon says where the link is from, so a row of them reads as a set
  (eight X posts) rather than as broken pictures.

## Options

| Option                       | Tradeoff                                                      |
| ---------------------------- | ------------------------------------------------------------- |
| Bare tile                    | Quietest, but looks like it is still loading forever.         |
| Faint picture glyph          | Clear, but a row of them looks like an error.                 |
| Site's mark (icon, faded)    | Says where the link is from; adds a small coloured icon.      |
| Title on the tile (previous) | Useful only where no title shows; repeats it everywhere else. |

## Decision

The maintainer chose the site's mark. A picture slot keeps its size and shows
the bare tile while the picture loads; when the link has no picture, or it is
known not to load, the slot shows the site's icon, faded, on a soft square in
the middle, or the site's initial when there is no icon. The Mac app draws
every picture through one piece, `apps/native/src/shell/picture.rs`, so new
views get the same stand-in. The rules are kept in the product spec's Link
Experience section.
