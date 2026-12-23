# Sunrise Resourcify

An in-game resource pack, data pack and shader pack browser and updater for [Sunrise](https://playsunrise.net), ported as a native mod from [DeDiamondPro/Resourcify](https://github.com/DeDiamondPro/Resourcify).

## What it does

- Browse and search Modrinth for resource packs, data packs and shader packs, and install them into your game folder.
- Check installed packs for updates and update them from the same screen.
- Adds a Resourcify button to the title screen and the pack selection screens.
- Everything is kept inside your Minecraft instance folder (`resourcepacks/`, `shaderpacks/`, and a world's `datapacks/`).

## Network

The mod contacts only Modrinth: `api.modrinth.com` (search, project and version metadata, update checks) and `cdn.modrinth.com` (downloading the files you pick and their icons/gallery images). It does not send account data or telemetry and has no ads.

It writes downloaded packs to `resourcepacks/`, `shaderpacks/` or `saves/<world>/datapacks/`, its settings to `config/resourcify.json`, and temporary downloads to `resourcify-temp/` (removed after each download).

## Licence

LGPL-3.0. Ported from Resourcify by DeDiamondPro. The original copyright and licence notices are kept in [`LICENSE`](LICENSE) and [`LICENSE.LESSER`](LICENSE.LESSER).
