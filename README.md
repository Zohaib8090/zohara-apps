# zohara-apps

Rust workspace for the user-facing tools that ship with Zohara OS but
aren't part of the Settings app. Each crate is a separate Arch package
on the [Zohara Packages OTA repo](https://github.com/Zohaib8090/zohara-packages).

## Crates

| Crate        | Binary                | Status     | Replaces |
|--------------|-----------------------|------------|----------|
| `update`     | `zohara-update`       | ⏳ TODO     | `zohara-update` (PyQt5) |
| `usermgr`    | `zohara-usermgr`      | ⏳ TODO     | `zohara-usermgr` (PyQt5) |
| `common`     | (library)             | 🟡 stub    | shared helpers |
| `calculator` | `zohara-calculator`   | Basic mode | KCalc |
| `calc-engine`| (library)             | Working    | the calculator's maths and editing rules, without GTK |
| `ui`         | (library)             | Working    | the look and the parts all GTK apps share, see [ui/README.md](ui/README.md) |

`zohara-welcome` and `zohara-migrate` are not in this repository any more: the real ones are in the main repo
([Zohaib8090/zohara](https://github.com/Zohaib8090/zohara), folder `zohara-welcome`). Two repositories must not publish a
package with the same name: they overwrite each other in a channel (found and fixed 2026-10-06).

The end goal: **zero Python in the live ISO**. The Settings app is
already Rust (`Zohaib8090/zohara-settings`); this workspace replaces
the four remaining Python/PyQt5 user-facing tools.

`welcome` is the last app in the "flat, no-gradients, no-glass" UI
redesign underway across the OS — see
[zohara-settings/docs/UI-REDESIGN.md](https://github.com/Zohaib8090/zohara-settings/blob/main/docs/UI-REDESIGN.md)
for the design language and current status, including a known bug there:
`welcome`'s launch buttons treat a successful process spawn as success and
close the window even when `migrate`/`usermgr` immediately exit(1) as
stubs.

## Build

```sh
cargo build --release
# binaries in target/release/zohara-{welcome,update,usermgr,migrate}
```

## CI

`build.yml` builds all 4 binaries and uploads them to the matching
channel release in `Zohaib8090/zohara-packages`:
- push to `main` → stable
- push to `beta` → beta
- workflow_dispatch with channel=alpha → alpha

The `PACKAGES_DISPATCH_TOKEN` secret (a PAT with `repo` scope on the
packages repo) lets the workflow cross-dispatch and update
`zohara.db` + `apps.json` automatically. Without it, the binaries
upload but the channel's package database isn't refreshed.
