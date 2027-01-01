# Built-in extension previews

These static 600 × 240 previews were captured locally from the actual bundled project UI. They are not live extension content and never load user records or network resources.

- `chestnut-preview.webp`: `extensions/chestnut/build.mjs` output `dist/preview.html`, prepared with its built-in synthetic data; crop of the real preview stage with the pet zoomed.
- `news-preview-zh.webp` / `news-preview-en.webp`: `extensions/news/reader.mjs`, `reader.css` and `session.mjs` mounted with fabricated sample titles and local in-memory host, cropped to the top of the board. No source network calls.

The gallery shows each preview only if the corresponding ID is reported by the trusted extension registry and the visible label identifies sample data. No website or installer URL is embedded in the assets.
