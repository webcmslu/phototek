# Phototek on the AUR (Arch Linux, Omarchy)

`phototek-bin` installs the `.deb` of a GitHub release on Arch:

```sh
yay -S phototek-bin
```

## Publish a new version

After each release, in this folder:

1. Set `pkgver` to the new version and `pkgrel=1` in `PKGBUILD`.
2. `updpkgsums` (from `pacman-contrib`) puts the new `.deb`'s checksum in.
3. `makepkg -si` to build and install it once, then start `phototek`.
4. `makepkg --printsrcinfo > .SRCINFO`
5. Copy `PKGBUILD` and `.SRCINFO` into the AUR clone
   (`git clone ssh://aur@aur.archlinux.org/phototek-bin.git`), commit, push.

The first push creates the package; the AUR account needs an SSH key
(https://aur.archlinux.org, My Account → SSH Public Key).

The binary links only libraries whose names are stable across
distributions (WebKitGTK 4.1, GTK 3, libheif, glib, libsoup 3) and runs
`ffmpeg` as a command, so the Debian build works as is.
