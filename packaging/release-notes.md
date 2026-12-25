**Orbit** by Phylax: one place for YTM Starcast, Nova, YTDL-UI, xmas-tui, RPCortex Studio and Dot. Each download is the program itself: nothing to unpack, and nothing else to install.

**New in 0.8.9**

- **Dot, a small cat for your desktop.** He's the mascot of Phylax: he comes along with your pointer, sits on your windows and falls asleep. Orbit installs, updates and removes him on Windows, macOS and Linux. His page has his size, how much he follows you, his name and starting with the computer, and buttons to call him, throw yarn, give him a treat or send him away. He uses no network. This is his first release: he has been tried the most on Linux with KDE Plasma, and only built, not yet watched, on Windows and macOS. More about him: https://phylaxlabs.app/dot
- **NovaLabs is now Phylax.** Same project, new name.

**New in 0.8.8**

- **Orbit can let you open an RPCortex board's USB port.** When you can't open it, installing RPCortex Studio offers to add a rule for RPCortex boards (the system asks for your password; Orbit never sees it). It works at once, with no logging out, and covers boards you plug in later. The rule stays if you remove RPCortex Studio.

**New in 0.8.7**

- **RPCortex Studio's settings in Orbit change RPC Studio too.** Its theme, the account it logs in as, whether it reconnects to the last board when it opens, and its animations are all in its settings in Orbit, and an open RPC Studio picks up a change at once. *Open it in Orbit's theme* now opens the desktop app in Orbit's theme as well, until you give RPC Studio a theme of its own: then that one is what it opens in. Orbit keeps only the account's name, never a password.
- **RPC Studio's own icon on Linux:** its name and icon in the title bar and the taskbar, once Orbit has refreshed its menu entry. Update or reinstall RPCortex Studio from Orbit to get it (with the RPCortex Studio release after 1.6.2; for 1.6.2 and before, Orbit writes the entry the way those versions need).
- **Orbit tells you when `rpc` can't be found.** On Linux and macOS, RPCortex Studio's commands live in ~/.local/bin. When that folder isn't on your PATH, its page in Orbit says so and how to fix it, and installing or updating it offers to add the line to your shell's profile for you. When your login already adds it, Orbit says so, and that logging out and back in is all it takes.

**New in 0.8.6**

- **RPCortex Studio comes as a desktop app.** From RPCortex Studio 1.6.0, Orbit installs RPC Studio, its desktop app with a window of its own, next to the terminal program (which keeps the `rpc` command): an AppImage with an apps-menu entry on Linux, RPC Studio.app in your Applications folder on a Mac, and a Start-menu entry on Windows. *open* in Orbit opens the desktop app; the terminal program is a button away. Every file is still checked against the release's checksums, and releases before 1.6.0 install as they always did.

**New in 0.8.5**

- **RPCortex Studio**: control an RPCortex device from your computer (files, packages, firmware, logs and a terminal, over USB serial). Orbit installs its ready-made program on Linux (x86-64), Windows (x64) and Macs with Apple chips, checked against the release's checksums, with the `rpcortex-studio` and `rpc` commands (Linux and macOS) or a Start-menu entry (Windows). Its page in Orbit shows whether a board is plugged in, opens it in a terminal in Orbit's theme, and sets its own theme. On Linux, Orbit checks that you may open the board's serial port and says how if not.

**New in 0.8.4**

- **Support for very old versions is retired.** Orbit no longer moves a computer from Pocketfader and YTM Beacon to YTM Starcast (they became YTM Starcast in Orbit 0.4.0), and Orbit's downloads are published only under their usual names. If a computer still has Pocketfader or YTM Beacon, remove them with their own uninstallers, then install YTM Starcast from Orbit. An Orbit for Android older than 0.3.5 can't update itself any more: install the new one from this page.

**New in 0.8.3**

- **Every app has a settings button**, on its card and its page. It shows the settings Orbit can see (and change, where the app allows it), and a button that opens the app's own settings in the app itself.
- **Short notes before an update:** what's new in each version since the one you have, a few lines each from the app's release notes, with a link to the full notes. On Android too.
- **The side bar shows only the apps installed on this computer.** Every app keeps its card on the overview; *Show apps that aren't installed in the side bar* in orbit settings brings the others back.
- **YTDL-UI gets a page in Orbit** once it's installed: whether it answers, start, stop and *start at login* (Linux), its settings, and a way into its admin console.
- **The apps' own icons:** xmas-tui now shows its own icon, and Orbit checks every icon against the app's repository.
- **Easier to read on dark themes:** lists such as *Language* and links are drawn in the theme's colours instead of the system's light ones.

**New in 0.8.2**

- **Orbit has a new license.** From this version on, Orbit is source-available: anyone may read its code, build it for themselves and use it, but not redistribute it, publish a modified version or pass it off as their own. Versions up to 0.8.1 stay under the MIT License they came with. Nothing changes in how Orbit works.

**New in 0.8.1**

- **xmas-tui gets a page in Orbit** once it's installed: whether the wallpaper runs, start, stop and *start at login* (Linux), buttons for its own settings and for playing in a window, and its general settings (frame rate, size, snow, wind, time of day, your villager, clock, widgets, weather, sound). xmas-tui applies them at once; Orbit changes only those, so everything else in its settings file stays as it is.
- **Installing xmas-tui on Linux installs what it needs, if you like:** kitty (from your system's packages, or kitty's own build just for you when those are too old) and ffmpeg for its moving lock screen. Anything that needs the administrator waits for the system to ask for your password; nothing is installed without it.
- **The xmas-tui command** works after Orbit installs it (a link in `~/.local/bin`).
- Choices with many options are a list.

**New in 0.8.0**, a milestone: it comes for every system, Macs and ARM computers included.

- **Orbit in your language:** Spanish, French, German, Portuguese (Brazil), Italian, Russian, Japanese, Chinese (Simplified) and Korean, besides English. Orbit follows your system's language; choose another under *Language* in orbit settings (on Android: settings → language). Its window, the apps' install steps, checks and messages, and its notifications are all translated.

**New in 0.7.1**

- **xmas-tui on Android:** its live wallpaper can be installed and updated from Orbit on your phone (Android 7 and newer). Open it and tap *Set as live wallpaper*. Orbit 0.6.0 and newer on Android already offer it.
- **Android: an app's version sits beside its name**, so a long description no longer runs into it.

**New in 0.7.0**, a milestone: it comes for every system, Macs and ARM computers included.

- **YTDL-UI**: download video and audio from YouTube and 1,800+ other sites, from a page in your browser (yt-dlp and ffmpeg). On Linux, Windows and macOS, x64 and ARM. Orbit installs its ready-made app just for you, adds it to the apps menu (the Start menu on Windows), and on Linux and macOS can keep it running in the background at http://localhost:5000. Its card says what else helps: Deno or Node.js for YouTube's higher qualities, and ffmpeg from Homebrew on a Mac.
- **xmas-tui**: a cozy Christmas village as your desktop wallpaper, to walk around and play in. On Linux (x86-64, KDE Plasma 6, Sway, Hyprland and other Wayland desktops with layers, with kitty 0.36 or newer) and Windows 10 and 11. Orbit checks those first, then runs xmas-tui's own installer just for you, with *run at startup* as a choice on Windows.
- Both update themselves as well, and Orbit shows the version each one is on either way. Removing them keeps their settings unless you tick the box.

**New in 0.6.1**

- **Android: a notification when an app you have gets an update.** Orbit looks every few hours in the background and says so once per version; each app has its own switch in Orbit's settings (all on to begin with), where Android 13 and newer also ask whether Orbit may show notifications.
- **Android: a theme in your phone's own colours** (*material you*, on Android 12 and newer): Orbit's look in the colours Android takes from your wallpaper, light or dark as your phone is.
- **Android: a release that's new for other systems only no longer shows as an update.** Nova's server-only releases carry the same Android app as before: Orbit compares that app with the one you have and says it's up to date (and why), instead of offering it again. An update whose app turns out not to be newer isn't installed again either.

**New in 0.6.0**, a milestone: it comes for every system, Macs and ARM computers included.

- **No console windows on Windows.** Orbit runs everything in the background without a window, and starts YTM Starcast hidden (also right after installing it), so no window can end it when closed. Checked on a real Windows desktop with every build.
- **Start, stop and restart YTM Starcast on Windows**, and switch *start at login*, from its page in Orbit, as on Linux.
- **YTM Starcast's page shows where to open it on your phone:** its addresses, and a QR code to scan (with YTM Starcast 0.2.0-alpha.10 and newer). YTM Starcast's own window is left out when Orbit installs it (a choice in the install brings it back), and on Windows its log is on its page.
- **Nova's page shows where Nova answers** (this computer, your home network, your tailnet), says when it still needs setting up (with *set up nova* on its card), and lists what its check-up found, with Nova 0.9.23 and newer. Orbit follows Nova to another port, and on Windows shows its health too.
- **An app that isn't installed says so**, with its install button and nothing to open. An installed app that isn't running offers *start*.
- **Choose the ports:** Orbit's own in its settings (from its next start), and YTM Starcast's when you install or update it.
- **Installing Orbit for you shows each step** as it's done, and asks before Orbit starts again from its new place.
- **The apps' names, descriptions and icons come from Orbit's repository**, kept for when GitHub can't be reached: a renamed app or a new icon shows in the Orbit you have, without an update. On Android, new apps can arrive this way too.
- **Android: Orbit offers the newest release that has the Android app**, and says when a newer one is out for other systems only. Orbit 0.3.4 and older on Android can update itself to this release.
- **Updating YTM Starcast on Windows keeps its options** (an access token, a port).

**Earlier in 0.5:** when GitHub's limit for requests is used up, Orbit says so and when it resets (0.5.9); Orbit installs for you on Windows too, and `orbit --uninstall` (0.5.8); a desktop notification when Nova waits for your approval (Linux), the window keeps its side bar at any size, and the paper theme is easier to read (0.5.7); Nova's card approves a browser, and its code box takes a pasted `sudo nova approve …` line (0.5.5); YTM Starcast's card brings up YouTube Music and YTM Starcast's settings in it (0.5.5, with YTM Starcast 0.2.0-alpha.5); Orbit installs on Linux without a password, and its window shows Orbit's icon (0.5.4); the keys at the bottom are buttons too (0.5.4); Macs and ARM computers get builds at milestones, and Orbit there updates itself to the newest release with a build for it (0.5.3); a `.deb` for Debian and Ubuntu, and builds for ARM (0.5.2); Orbit updates itself in the background (0.5.1); Orbit is one small, fast program with its own window, and offers to install the web engine it needs (0.5.0).

**New in 0.4.0:** Pocketfader and YTM Beacon are now one app, YTM Starcast, and moving over takes one click: Orbit puts YTM Starcast in place, stops Pocketfader, removes YTM Beacon with its own uninstaller (your choice), and your settings and paired phones carry over. Remove the YTM Beacon extension from your browser yourself, and add YTM Starcast's extension (`ytm-starcast-extension.zip` in YTM Starcast's release). On Android, the Pocketfader app updates to YTM Starcast in place.

**Earlier in 0.3:** updates happen in place, and Orbit restarts on the new version by itself (0.3.5); Orbit updates itself on Linux and Windows (0.3.1) and on a Mac (0.3.4); an app's card offers its update as soon as Orbit opens; one window after a restart; the overview shows what each app is doing; Nova on Windows (a preview), installed, updated and removed by Orbit; Nova's release signature checked by Orbit itself everywhere, Android included.

| System | Download | Then |
|---|---|---|
| **Windows** (10 and 11, 64-bit) | `orbit-windows-x64.exe` | run it, then *install orbit* at the top puts it in the Start menu and the installed apps (no administrator) |
| **Windows on ARM** | `orbit-windows-arm64.exe` | run it |
| **macOS, Apple chips** (M1 and newer) | `orbit-macos-apple-silicon.dmg` | open it, drag **Orbit** onto **Applications** |
| **macOS, Intel** | `orbit-macos-intel.dmg` | open it, drag **Orbit** onto **Applications** |
| **Debian, Ubuntu, Mint, Pop!_OS…** | `orbit-linux-x86_64.deb` | open it with your software installer, or `sudo apt install ./orbit-linux-x86_64.deb`; then Orbit is in your apps menu |
| **Debian, Ubuntu… on ARM** (64-bit) | `orbit-linux-arm64.deb` | the same, with this file |
| **Other Linux** (x86-64) | `orbit-linux-x86_64` | allow it to run once (`chmod +x orbit-linux-x86_64`, or Properties → *Allow executing as program*), run it, then *install orbit* at the top puts it in your apps menu (no password) |
| **Other Linux on ARM** (64-bit) | `orbit-linux-arm64` | the same, with this file |
| **Android** 5.0 and newer | `orbit-android.apk` | install it, then install YTM Starcast and Nova from it |

**First launch on Windows and macOS.** These programs aren't code-signed (that needs a paid certificate), so Windows may show "Windows protected your PC" (choose *More info*, then *Run anyway*) and macOS may say the app can't be opened (right-click **Orbit** in Applications, choose *Open*, then *Open*).

Closing Orbit's window ends it.

Check downloads against `SHA256SUMS`. This is a pre-release.
