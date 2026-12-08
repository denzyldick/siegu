# Collection Sharing

Siegu allows you to share individual collections (albums) with others in a read-only, view-only mode.

## How It Works

```
You (Host)                           Friend (Guest)
     │                                    │
     │  1. Open a collection              │
     │     → tap "Share" in menu          │
     │     → see sharing info             │
     │                                    │
     │  2. Share via signalling server    │
     │     → connection coordinated       │
     │     → WebRTC data channel opens    │
     │                                    │
     │  3. Friend views in browser        │
     │     → opens share link             │
     │     → sees ONLY your collection    │
     │     → photos stream, not downloaded│
     │                                    │
     │  4. Session ends                   │
     │     → all data cleared             │
```

## Sharing Requirements

Collection sharing requires a **signalling server** to coordinate the secure WebRTC connection between your device and the viewer's browser.

### Hosted Service

The easiest option: [siegu.io/connect](https://siegu.io/connect)

- No setup required
- Works across networks (not just LAN)
- Secure, encrypted connections

### Self-Hosted

Run your own signalling server. See [SIGNALLING.md](SIGNALLING.md) for setup instructions.

### Over the internet / mobile data

Sharing across networks (including guests on **cellular data**) depends on the
two devices finding a path to each other. When the networks block a direct
connection (symmetric NAT, carrier-grade NAT on mobile data), a TURN relay
carries the encrypted stream. You have two ways to provide one:

- **Free, built-in**: enable the relay in Siegu's Settings — the host runs TURN
  itself, no separate server — see [NAT Traversal & TURN](turn.md).
- **Pro**: the hosted `siegu.io` relay includes TURN, so sharing works from any
  network with zero router configuration.

## Desktop App (local, for now)

The desktop app's **Share Collection** action (`… → Share Collection`) starts a
local signalling + web server and generates a browser share link
(`http://127.0.0.1:PORT/#CODE.TOKEN.ALBUM`). Opening it loads the view-only web
client and shows only that collection; granting/copying/stopping happens right
in the dialog. For now the link works on the same computer — cross-network
sharing goes through a signalling server (see
[Remote & hosted](sharing.md#sharing-requirements) and the single base-domain
switch in `src/services/appConfig.ts`).

## Person-Based Live Sharing (Pro, issue #17)

A host with a **Pro** tier can share a *person* instead of a collection:
every current and future photo of that person is auto-pushed to one
explicitly trusted, already-linked device (e.g. every photo of your kids,
straight to the grandparents' device), where it lands as a persistent
backup in their library — not a streaming view.

How it works:

1. **Choose a person + recipient** — `start_person_share` (`person_id`,
   `recipient_device_id`). The recipient must already be a linked peer
   device; there is no sharing to strangers or by link.
2. **Backfill** — photos the person already appears in are queued at once.
3. **Auto-push** — when face analysis indexes a new photo of that person,
   the match hook queues it (`person_share_pending`); the mesh layer drains
   the queue over the existing WebRTC data-channel file transfer
   (`SyncMessage::SyncFile` → `FileRequest` → chunks) whenever a session
   with that recipient is live, or on the next connect if they were offline.
4. **Stop** — `stop_person_share` revokes the share: no future pushes.
   Already-sent files stay with the recipient, like any backup.

Pro gating is enforced twice: at share start (`start_person_share` fails
for the free tier) and at push time (`MeshManager::push_pending_person_shares`
re-checks the tier before every send), so pushes stop the moment Pro lapses.
`list_person_shares` / `list_person_share_photos` (Owner tier) show active
shares, pending counts, and the person-scoped photo manifest.

Privacy: face embeddings **never leave the device** — the wire format
(`PhotoSyncInfo`) carries face ids, crop paths and person ids only.
Received photos are never re-shared: the match hook only queues local
photos, so a peer's backup cannot be pushed on to a third device.

RPC commands: `start_person_share`, `stop_person_share`,
`list_person_shares`, `list_person_share_photos` (all Owner tier; see the
generated contract in `shared/generated/rpc-commands.ts`).

## What the Viewer Can See

- **Only the shared collection** — the viewer cannot access other photos or collections
- **Read-only** — no editing, deleting, or modifying capabilities
- **Streaming only** — photos are not downloaded to the viewer's device

## What the Viewer Cannot See

- Other collections or the full library
- File system paths or device information
- AI analysis results (unless included in the stream)
- Any metadata beyond what's in the shared photos

## Privacy & Security

### Data Flow

1. Photos stream directly from your device to the viewer via WebRTC
2. No photos are stored anywhere in between
3. The signalling server only coordinates the connection (relays encrypted SDP/ICE data)
4. If no direct path exists, a TURN relay forwards the encrypted stream between the devices — it never stores or reads the content

### Session Security

- Sessions auto-expire after 30 minutes
- All data is cleared from the viewer's browser when the session ends
- Blob URLs are revoked to prevent cached access
- The URL hash is cleared to prevent re-loading

### Anti-Crawling

- `robots.txt` blocks all search engines
- Meta tags prevent indexing of shared content
- No server-side caching of shared photos

## Mobile Photo Viewer

When viewing shared photos on mobile:

- **Swipe left/right** — navigate between photos
- **Swipe up** — jump to previous time period
- **Swipe down** — jump to next time period
- **Double-tap** — toggle favorite (if connected to your library)

## Troubleshooting

### "Session ended" immediately

- The signalling server may not be running
- Check that the URL is correct (includes CODE.TOKEN in the hash)

### Photos not loading

- Ensure both devices can reach the signalling server
- Check firewall settings for WebRTC (STUN/TURN ports)
- Try a different network if on restrictive WiFi
- On mobile data, a TURN relay is usually required — see [NAT Traversal & TURN](turn.md)

### Viewer sees "Access denied"

- The collection may not exist or the link may be expired
- Ask the host to generate a new share link

## Architecture

```
Host Device (Tauri)
  │
  ├── Embedded web server (serves webclient/dist/)
  ├── Embedded signalling server (LAN mode)
  │
  └── WebRTC data channel
        │
        └── Guest Browser
              ├── webclient/index.html
              ├── WebRTC peer connection
              └── Gallery + Preview UI
```
