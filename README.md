<div align="center">

<img src="assets/Lyriq.png" width="96" alt="">

# Lyriq

**Animated lyrics for whatever is playing on your PC.**

Play a song in Spotify, Apple Music, a browser or almost any other player. Lyriq finds the words and performs them in time, full screen or in a window.

[**Download LyriqSetup.exe**](../../releases/latest)

Windows 10 and 11, 64-bit

<img src="docs/hero.gif" width="720" alt="Six of Lyriq's lyric styles playing one after another">

</div>

## What it does

- **31 lyric styles**, from clean word-by-word to neon signs, constellations and chat bubbles.
- **9 backgrounds** that take their colours from the album cover. Two of them play the album's animated cover when there is one.
- **Two monitors at once**, each with its own style and background.
- **Follows the music.** Bass and beats move the backgrounds, and long held notes are held on screen.
- **Finds lyrics by itself** and keeps them for next time. Press `V` if you want another version.
- **Match the vibe** picks a style and background to suit each song.
- Written in Rust on Direct3D 11. One file, about 10 MB, nothing else to install.

## A few of the styles

<table>
<tr><td align="center"><img src="docs/flip.gif" width="280" alt="Flip Bounce, on Afterglow"><br><sub>Flip Bounce, on Afterglow</sub></td><td align="center"><img src="docs/neon.gif" width="280" alt="Neon sign, on Rain on glass"><br><sub>Neon sign, on Rain on glass</sub></td><td align="center"><img src="docs/orbit.gif" width="280" alt="Orbit, on Milky Way"><br><sub>Orbit, on Milky Way</sub></td></tr>
<tr><td align="center"><img src="docs/stars.gif" width="280" alt="Constellation, on Milky Way"><br><sub>Constellation, on Milky Way</sub></td><td align="center"><img src="docs/depth.gif" width="280" alt="Depth, on Milky Way"><br><sub>Depth, on Milky Way</sub></td><td align="center"><img src="docs/slot.gif" width="280" alt="Slot Machine, on Afterglow"><br><sub>Slot Machine, on Afterglow</sub></td></tr>
<tr><td align="center"><img src="docs/persp.gif" width="280" alt="Perspective"><br><sub>Perspective</sub></td><td align="center"><img src="docs/orb.gif" width="280" alt="Orb, on Album art"><br><sub>Orb, on Album art</sub></td><td align="center"><img src="docs/slant.gif" width="280" alt="Slant"><br><sub>Slant</sub></td></tr>
<tr><td align="center"><img src="docs/book.gif" width="280" alt="Book"><br><sub>Book</sub></td><td align="center"><img src="docs/news.gif" width="280" alt="Dramatic News"><br><sub>Dramatic News</sub></td><td align="center"><img src="docs/poster.gif" width="280" alt="Kinetic Poster"><br><sub>Kinetic Poster</sub></td></tr>
</table>

<details>
<summary>All styles and backgrounds</summary>

- **General:** Flip Bounce, Adaptive Motion, Glide, Cascade, Ripple, Full Screen
- **Movement:** Focus, Perspective, Slant, Depth, Orbit, Orb, Slot Machine, Hinge, Twist
- **Animation:** Kinetic, Kinetic Poster, Needle, Dramatic News, Liquid, Liquid Metal, Droplet
- **Scenes & objects:** Book, Messages, Atelier, Code, Handwritten, Neon sign, Web, Branches, Constellation

**Backgrounds:** Default, Plain black, Album art, Animated album art, Light flow, Afterglow, Rain on glass, Aurora, Milky Way

</details>

### One song, two monitors

<img src="docs/two-monitors.gif" width="860" alt="The same song on two monitors, neon on rain on the left and Orbit on the Milky Way on the right">

## Install

1. Download **LyriqSetup.exe** from the [latest release](../../releases/latest).
2. Run it and click **Install Lyriq**. It installs for your user only and needs no administrator.
3. Play some music.

<img src="docs/installer.png" width="560" alt="The Lyriq installer">

Windows may show "Windows protected your PC", because the file isn't signed with a paid certificate. If you trust it, click **More info**, then **Run anyway**.

To remove it, go to Windows **Settings > Apps > Installed apps > Lyriq > Uninstall**. Your settings and saved lyrics stay unless you tick the box to delete them.

## Using it

Move the mouse and click the gear, or press `Ctrl + ,` from any program, to open Settings.

<img src="docs/settings.gif" width="720" alt="Lyriq's settings: hovering over presets to play them and picking one">

- **Simple** shows every style and background as a moving preview. Click one and it changes straight away.
- **Advanced** has everything else: colours, timing, performance, shortcuts and a search box.
- Closing Settings keeps what you picked. **Cancel** or `Esc` undoes it.
- For a second monitor, open **Simple > Monitors** and turn on "Show lyrics on a second monitor too".

<table>
<tr><td align="center"><img src="docs/settings-backgrounds.png" width="280" alt="Backgrounds in Simple settings"><br><sub>Backgrounds</sub></td><td align="center"><img src="docs/settings-monitors.png" width="280" alt="Monitor settings"><br><sub>Two monitors</sub></td><td align="center"><img src="docs/settings-advanced.png" width="280" alt="Advanced settings"><br><sub>Advanced</sub></td></tr>
</table>

| Key | What it does |
| --- | --- |
| `Ctrl + ,` | Settings, from any program |
| `F11` | Full screen |
| `Esc` | Leave full screen, or hide to the tray |
| `[` `]` | Lyrics earlier or later (with `Shift`, bigger steps) |
| `\` | Reset the timing of this song |
| `V` | Another version of the lyrics |
| `F` `B` | Next favourite style, next favourite background |
| `Shift + F` | Star the style on screen |
| `F3` | Frame rate |

All of them can be changed in **Advanced > Controls**.

## Where the music comes from

| Source | Setup |
| --- | --- |
| **Windows** (default) | None. Works with players that show up in Windows' media controls. |
| **Spotify** | Tighter sync. Needs Spotify Premium and a free Client ID, see below. |
| **Cider** | Tighter sync for Apple Music. Keep Cider running, and paste its API token if it asks for one. |

<details>
<summary>Connecting Spotify</summary>

1. Open the [Spotify developer dashboard](https://developer.spotify.com/dashboard) and create an app.
2. Add this redirect URI exactly: `http://127.0.0.1:5822/callback/`
3. Copy the app's **Client ID**.
4. In Lyriq, open **Simple > Music source**, choose **Spotify**, paste the Client ID and click **Connect Spotify account**.
5. Approve it in the browser, then click **Save**.

</details>

## If something isn't right

- **"Waiting for music":** check that the song shows in Windows' own media pop-up. If it doesn't, the player isn't sharing it with Windows.
- **Lyrics early or late:** press `[` or `]` for one song, or use the timing slider in **Advanced > Playback**. Bluetooth headphones often need it.
- **Wrong words:** press `V`.
- **Slow:** choose a lower **Graphics quality** in **Advanced > Performance & storage**.
- **Anything else:** open an issue and attach `%LocalAppData%\Lyriq\lyriq-rust.log`. It lists the songs you played, so read it first.

## What it connects to

Lyriq has no account and no server of its own. It sends the song's title and artist to public services to find things:

- Lyrics: LRCLIB and NetEase Cloud Music
- Covers and artist details: iTunes, Deezer, MusicBrainz and an animated artwork service
- Maps in the Messages style: OpenStreetMap services, with place names found in the lyrics
- ffmpeg, downloaded once, the first time an animated cover is prepared

## Building it yourself

Install [Rust](https://rustup.rs), then run `build.bat`. It makes `Lyriq.exe`, which runs without installing, and `LyriqSetup.exe`.

`Lyriq.exe --demo` plays a sample verse without any music.

| | |
| --- | --- |
| `src/app.rs` | windows and the frame |
| `src/styles.rs`, `src/shows.rs` | lyric styles |
| `src/scene.rs`, `shaders/` | backgrounds |
| `src/prefs.rs`, `src/ui.rs`, `assets/settings.xaml` | settings |
| `src/lyrics.rs` | finding and merging lyrics |
| `src/media.rs`, `src/spotify.rs`, `src/cider.rs` | what is playing |
| `src/setup.rs`, `src/tune.rs` | the installer and its music |

## Credits

- Emoji: [Noto Emoji](https://github.com/googlefonts/noto-emoji) by Google
- Fonts: [Poppins](https://github.com/itfoundry/Poppins) and Archivo, under the SIL Open Font License
- Maps: © OpenStreetMap contributors
- The Light flow background is a port of the light shader behind Wayglim

Lyrics and covers belong to their owners. Lyriq is not affiliated with Spotify, Apple, Cider or any other service named here.
