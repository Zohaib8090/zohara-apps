# zohara-apps

Rust workspace for the user-facing tools that ship with Zohara OS but
aren't part of the Settings app. Each crate is a separate Arch package
on the [Zohara Packages OTA repo](https://github.com/Zohaib8090/zohara-packages).

## Crates

| Crate        | Binary                | Status     | Replaces |
|--------------|-----------------------|------------|----------|
| `update`     | `zohara-update`       | 🟢 ported  | `zohara-update` (PyQt5) |
| `usermgr`    | `zohara-usermgr`      | ⏳ TODO     | `zohara-usermgr` (PyQt5) |
| `common`     | (library)             | 🟡 stub    | shared helpers |

`zohara-welcome` and `zohara-migrate` are not in this repository any more: the real ones are in the main repo
([Zohaib8090/zohara](https://github.com/Zohaib8090/zohara), folder `zohara-welcome`). Two repositories must not publish a
package with the same name: they overwrite each other in a channel (found and fixed 2026-10-06).

The end goal: **zero Python in the live ISO**. The Settings app is
already Rust (`Zohaib8090/zohara-settings`); this workspace replaces
the remaining Python/PyQt5 user-facing tools. `usermgr` is still a stub
that prints a message and exits.

## Build

```sh
cargo build --release
# binaries in target/release/zohara-{update,usermgr}
```

## CI

`build.yml` builds both binaries on every push to `main` or `beta`, packages
them with `makepkg` and keeps the packages as the run's artifact. It does not
publish by itself: `publish-alpha.yml` sends every finished build on `main` to the
alpha channel of `Zohaib8090/zohara-packages`, and beta and stable are chosen
on the release admin site.

The alpha step needs the `PACKAGES_DISPATCH_TOKEN` secret (a PAT that may start
workflows in the packages repo). Without it the build is not published.

## License

Copyright (c) 2026 Zohaib Baig. Released under the [MIT No-AI License](LICENSE): the MIT terms plus one restriction.
You may use, copy, change and share this project, but you may not train AI models on it or feed its code to AI tools.
Because of that restriction it is not the standard MIT License and not open source by the usual definition.

Versions released before this change stay under their earlier license (MIT or GPL-3.0-or-later).

The texts of the earlier licenses are in [licenses/earlier](licenses/earlier).
