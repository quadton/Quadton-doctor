# Quadton Doctor website

The public site for Quadton Doctor: landing page, downloads, features, terms and privacy.

Plain HTML, one stylesheet and one small script. No framework and no build tool beyond a
short Node script, so the output is a folder of static files and the page starts painting
with the first request.

## Run it locally

```sh
cd website
npm run build     # writes website/dist
npm run serve     # http://localhost:4178
```

`npm run serve` is a 40-line static server with no dependencies. Any other static server
works too: `npx serve dist`, or the Vercel command line.

## Build

```sh
npm run build
```

The output is **`website/dist`**. The build:

- fills every `{{TOKEN}}` in the HTML from `release.json`;
- copies `assets/banner.png`, `assets/icon-1024.png`, `assets/icon.svg` and every
  `shots/*.png` from the repository root, unchanged;
- fails if a token is unknown, or if a page links to a local page the build did not write.

## A new version is one edit

Open `release.json` and change the version, the tag, the three file names, the byte sizes
and the SHA-256 values. Everything on the pages follows: the download buttons, the
sizes, the copyable hashes, the `Get-FileHash` line and the footer.

## Deploy to Vercel

The site needs no server, no database and no secrets. `vercel.json` already names the build
command and the output folder.

Dashboard: import the repository, set **Root Directory** to `website`, and let it build.
The output directory is `dist`.

Command line, from `website/`:

```sh
npx vercel --prod
```

There is no deploy workflow in GitHub Actions yet. Deployment comes in a later piece.

## What is in here

| Path | What it is |
| --- | --- |
| `release.json` | The only place the version, file names, sizes and hashes live |
| `build.mjs` | The build: fill tokens, copy files, check links |
| `serve.mjs` | A tiny static server for local use |
| `src/*.html` | The five pages |
| `src/assets/style.css` | Light and dark themes, one stylesheet |
| `src/assets/site.js` | Theme switch, cookie note, copy buttons |
| `shots/` | Screenshots of this site, for review |

## No tracking

No analytics, no cookies for tracking, no third-party scripts and no remote fonts. The only
state is in `localStorage`: your theme, and a flag that you read the cookie note. The
download files come from GitHub Releases, so GitHub sees a normal download request.
