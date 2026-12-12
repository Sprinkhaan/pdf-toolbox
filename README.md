# PDF Toolbox

A local desktop app for editing PDF metadata and rearranging pages. Built with Tauri, Rust, React and TypeScript.

- **Metadata** — Edit the title, author, creator, dates and custom PDF fields. View XMP properties or edit the full XML packet.
- **Pages** — Preview pages, then drag the thumbnails to change their order. Arrow buttons offer one-step moves.

Open or drop a PDF into the app. **Save** writes both tools’ pending changes to the original file. PDF processing happens locally.

## What’s next

The goal is to build a broader PDF toolbox one tool at a time. Filling in forms and placing signatures on pages are next on the list.

## Run locally

Install Node.js 22.13 or later, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform.

```sh
npm ci
npm run tauri dev
```

The app has been built for macOS. Windows is a target platform and still needs manual verification.

## Tests

```sh
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

The tests cover page moves, saving and reopening a reordered PDF, and preserving page content and metadata.
