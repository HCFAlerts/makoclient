# Peakstone ↔ Mako launcher contract (v1)

Source of truth for both repositories: `Jan1k1/mako-client` (this file) and `Jan1k1/peakstone`. Change it only here, with the founder's approval. Within v1 only additive changes are allowed (new optional fields, new endpoints); anything breaking goes to v2 under a new path.

Peakstone (peakstone.app) is the marketplace for Mako Client content. Today it also sells server plugins; Mako content is added as a new content type next to them. See [14-peakstone.md](14-peakstone.md) for the ecosystem.

## Principles

- **Not tied to one game version.** Every version lists the game versions it supports (`1.8.9` now; `1.21.11`, `26.x` later) and the Mako mod API version it needs.
- **Open for more content types:** `mako_mod` first; later `resource_pack`, `shader_pack`, `cosmetic`, `modpack`. One model with a `content_type` field.
- **Built for scale.** The launcher reads static, CDN-cached snapshots, never the database. Files are content-addressed and immutable, served by the CDN, never by the web app. Download counts are aggregated off the hot path.
- **Private.** Requests carry no account, token or machine id. The launcher sends only what is in the URL.
- **Safe.** Every package is signed; the launcher rejects anything unsigned or mismatched. Mods run in Mako's WASM sandbox with declared permissions only.
- **Fair play.** No content that gives an unfair gameplay advantage. Every mod can be disabled by servers.

## Endpoints

Base: `https://peakstone.app/api/mako/v1`. All JSON is UTF-8. Responses carry an `ETag`; the launcher sends `If-None-Match`.

| Method and path | Served from | Cache | Purpose |
| --- | --- | --- | --- |
| `GET /snapshot.json` | CDN (static file, regenerated on every approved change) | `public, max-age=300` | Full catalog: every published project with its latest versions. |
| `GET /changes?since=<cursor>` | API | `public, max-age=60` | Projects and versions changed since a cursor. `410 Gone` if the cursor is too old: fetch the snapshot again. |
| `GET /projects?game=&type=&category=&q=&page=` | API | `public, max-age=60` | Search for the launcher's browse screen. 50 results per page. |
| `GET /projects/<id>` | API | `public, max-age=60` | One project with all versions. |
| `GET /files/<sha256>/<name>` | CDN (object storage) | `public, max-age=31536000, immutable` | Package and image files. |
| `POST /installs` | API | `no-store` | Optional, batched install counts: `{"installs":[{"id":"keystrokes","version":"1.0.0","count":1}]}`. No identifiers. Rate limited. |

Limits: 60 requests per minute per address on API endpoints (not on CDN files), 10 s timeout, 1 MiB maximum JSON response for search pages.

## Snapshot

```json
{
  "schema": 1,
  "generated": "2026-11-12T12:00:00Z",
  "cursor": "c_000123",
  "projects": [
    {
      "id": "keystrokes",
      "content_type": "mako_mod",
      "name": "Keystrokes",
      "summary": "Shows your movement keys and mouse buttons.",
      "author": "Mako",
      "built_in": true,
      "icon": "https://peakstone.app/api/mako/v1/files/3f2a…/icon.png",
      "page": "https://peakstone.app/mako/keystrokes",
      "categories": ["hud", "pvp"],
      "license": "Proprietary",
      "versions": [
        {
          "version": "1.0.0",
          "game_versions": ["1.8.9"],
          "mako_api": 1,
          "content_type": "mako_mod",
          "file": {
            "url": "https://peakstone.app/api/mako/v1/files/9c1d…/keystrokes-1.0.0.mpk",
            "sha256": "9c1d…",
            "size": 12345
          },
          "signature": "untrusted comment: …\nRW…",
          "key_id": "ps1",
          "permissions": ["hud", "input", "player_state"],
          "released": "2026-11-12",
          "changelog": "First release."
        }
      ]
    }
  ]
}
```

- `id`: lowercase slug, `[a-z0-9-]{2,40}`, never reused.
- Built-in mods keep their Mako ids, which use underscores (`toggle_sprint`) and are what servers send on `mako:control`. In the catalog the same id is written with hyphens (`toggle-sprint`); the launcher maps between the two by swapping `_` and `-`. Peakstone reserves the catalog form of every built-in id, so no other project can take it.
- `built_in: true` marks content that ships inside Mako; it has no `file` until it moves to the mod API.
- `categories`: `hud`, `pvp`, `performance`, `visual`, `utility` (more may be added).
- Unknown fields must be ignored by the launcher.

## Package (`.mpk`)

A zip file with:

| Entry | Required | Content |
| --- | --- | --- |
| `manifest.json` | yes | See below. |
| `mod.wasm` | for `mako_mod` | The WebAssembly module (the `entry` in the manifest). |
| `icon.png` | yes | 128×128 PNG. |
| `assets/` | no | Extra files the content needs. |

Limits: 25 MiB package, 50 MiB unpacked, 1,000 entries, no absolute paths or `..`.

`manifest.json`:

```json
{
  "id": "keystrokes",
  "name": "Keystrokes",
  "version": "1.0.0",
  "content_type": "mako_mod",
  "mako_api": 1,
  "game_versions": ["1.8.9"],
  "entry": "mod.wasm",
  "permissions": ["hud", "input", "player_state"],
  "author": "Mako",
  "license": "Proprietary",
  "homepage": "https://peakstone.app/mako/keystrokes"
}
```

## Mod permissions (v1)

| Permission | What the mod may do |
| --- | --- |
| `hud` | Draw on the HUD in its own area. |
| `input` | Read the player's own keys and mouse buttons; register its own key binds. |
| `player_state` | Read the player's own FPS, CPS, armour, potion effects, coordinates, facing, health, food, experience, held item and item counts. |
| `config` | Store and read its own settings. |

Nothing in v1 reads other players, entities, the world or the network. New permissions only through review and a new entry in this table.

## Signing

- Each package is signed with Peakstone's minisign (Ed25519) key. `signature` is the minisign signature file content; `key_id` names the key, so keys can be rotated.
- The launcher has the public keys compiled in and rejects a package if the signature, `sha256` or `size` does not match, or if the manifest disagrees with the catalog entry (`id`, `version`, `content_type`, `game_versions`, `permissions`).
- The private key never goes into a repository, CI, logs or chat.

## Install link

Project pages offer **Install in Mako**, which opens `mako://install/<id>@<version>` (for example `mako://install/keystrokes@1.0.0`). The launcher looks the version up in its catalog, shows the name, author, permissions and game versions, and installs only after the player confirms.

## Launcher behaviour

- Syncs `snapshot.json` on start and every 6 hours (ETag), then `changes` in between.
- Downloads files from the CDN, checks size, `sha256` and signature before writing them, and stores packages per game version.
- Shows Peakstone content in the Mods tab next to built-in mods; servers can disable any mod (disabled mods are shown, not hidden).
- Works offline with the last good snapshot.
