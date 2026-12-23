# Sunrise Resourcify

An in-game resource pack, data pack, shader pack and world browser and updater for [Sunrise](https://playsunrise.net), ported as a native mod from [DeDiamondPro/Resourcify](https://github.com/DeDiamondPro/Resourcify).

Work in progress — early port.

## What it does

- Browse and search Modrinth for resource packs, data packs, Iris/OptiFine shader packs and worlds, and install them into your game folder.
- Check installed packs for updates and update them from the same screen.
- Adds browse/update buttons to the pack screens.
- Everything is kept inside your Minecraft instance folder (`resourcepacks/`, `shaderpacks/`, `saves/`).

## Network

The mod contacts only Modrinth: `api.modrinth.com` (search, project and version metadata, update checks) and `cdn.modrinth.com` (downloading the files you pick). It does not send account data or telemetry and has no ads.

## Licence

LGPL-3.0. Ported from Resourcify by DeDiamondPro. The original copyright and licence notices are kept in [`LICENSE`](LICENSE) and [`LICENSE.LESSER`](LICENSE.LESSER).
