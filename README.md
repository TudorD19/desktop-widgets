# Desktop Widgets for Windows

Mac-style widgets that sit right on your desktop wallpaper, behind your other windows:

- 🎵 **Spotify**: the song that's playing, album art, a progress bar, and play/pause, next and back buttons
- ⛅ **Weather**: the temperature now plus a 6-day forecast (from Open-Meteo, free, no account)
- 🔋 **Battery**: your laptop's charge, and whether it's charging
- 🖼️ **Photo frame**: any picture you choose (pick several and they slowly rotate)
- 📅 **Calendar**: today's date and your next events from Google Calendar (or any calendar with an iCal link)
- ✳️ **Claude Status**: whether Claude is up or having problems, from Anthropic's public status page (checks every 2 minutes, click it to open the full status page)
- 📰 **News** *(new in 2.0)*: the latest headlines from BBC, NPR, The Guardian, The Verge and more, or any news site with an RSS feed. Click a headline to read it.
- 🕒 **World Clock** *(new in 2.0)*: a clock face for your time, plus up to three other cities
- 📊 **System Monitor** *(new in 2.0)*: how busy your computer is (processor, memory, disk space and internet speed)

![Widgets preview](docs/widgets-preview.png)

![Claude Status widget, normal and during an incident](docs/claude-status-preview.png)

![Calendar widget, with events and before setup](docs/calendar-preview.png)

![New in 2.0: News, World Clock and System Monitor widgets](docs/new-widgets-preview.png)

*(Previews use sample data.)*

**It costs nothing to run.** It's a normal Windows app. It never uses Claude or any AI, so no tokens are used, ever.

**It's light.** Version 2 is built with [Tauri](https://tauri.app) and Rust instead of Electron. It uses the web engine that's already part of Windows (WebView2) instead of shipping its own copy of Chrome, so the download is about 5 MB instead of 150 MB and it uses much less memory while it runs all day.

---

## Part 1: Install the app (about 1 minute)

1. Open this repo's **[Releases page](https://github.com/a-miras/desktop-widgets/releases/latest)** and download the file that ends in **`_x64-setup.exe`**.
2. Double-click it. Windows may show a blue box saying **"Windows protected your PC"**. That's because the app is homemade and not "signed" by a company. Click **More info** → **Run anyway**.
3. Click **Next** → **Install** → **Finish**. You don't need to be an administrator.
4. The widgets appear on the right side of your desktop, and a **Settings** window opens.

**Updates install themselves.** A few times a day the app checks for a new version. When there is one, it asks "Install now?". Click **Install now** and it closes for a few seconds, updates, and opens again. You can also check by hand in **Settings → Updates**.

> **Coming from version 1.x (the zip file)?** Install version 2 once by hand like above (1.x can't update itself).
> First quit the old app (right-click its tray icon → **Quit Desktop Widgets**). Then install. Version 2 copies over your
> city, photos, calendars, Spotify sign-in and widget positions by itself. When it works, delete the old `Desktop Widgets` folder you unzipped.

> Tip: The app also lives in your **system tray**: click the little **^** arrow near the clock at the bottom-right of your screen and look for the colorful four-square icon. Click it for Settings, right-click it to show/hide widgets or quit.

## Part 2: Set up the weather (30 seconds)

1. In **Settings → Weather**, type your city and click **Search**.
2. Click the right city from the list. Done! It updates every 15 minutes.
3. Pick **°F** or **°C**.

## Part 3: Add your photo (30 seconds)

1. In **Settings → Photo**, click **Choose photos…** (or click **Choose Photo** on the widget itself).
2. Pick one picture, or hold **Ctrl** and click several to make a slideshow.
3. Want it bigger? Turn on **Large photo widget**.

## Part 4: Add your Google Calendar (about 2 minutes)

You don't need to sign in to Google or set anything up. You just copy one private link from Google Calendar.

1. On a computer, open **https://calendar.google.com/calendar/r/settings** (the link in the app's Settings opens it for you).
2. On the left, under **Settings for my calendars**, click your calendar (usually your name).
3. Scroll down to **Integrate calendar** and copy the **Secret address in iCal format** (it ends in `basic.ics`).
4. In the app's **Settings → Calendar**, paste it and click **Add**.
5. Want more calendars (school, work, a shared family one)? Repeat for each. Each gets its own color.

The widget checks for changes every 5 minutes, so a new event can take a few minutes to appear.

> **Keep that link private.** Anyone who has it can see your calendar. The app stores it **encrypted, only on your laptop**. It's never put in this code. If you think it leaked, click **Reset** next to it in Google Calendar's settings and add the new one.
>
> If you don't see "Secret address", your school or work Google account may have turned it off. Personal Gmail accounts always have it.

## Part 5: Connect Spotify (about 5 minutes, one time only)

Spotify makes every app that shows your music get its own free "key" (called a **Client ID**). Here's how to make yours.

> **Heads-up:** Since February 2026, Spotify only lets people with **Spotify Premium** create these keys. If you use free Spotify, the other three widgets still work great. You can hide the Spotify widget from Settings.

1. Go to **https://developer.spotify.com/dashboard** and log in with your normal Spotify account.
2. If it asks, accept the Developer Terms.
3. Click **Create app** and fill in:
   - **App name:** `My Desktop Widgets` (anything works)
   - **App description:** `Widgets on my desktop` (anything works)
   - **Website:** leave empty
   - **Redirect URIs:** type exactly **`http://127.0.0.1:8888/callback`** and click **Add**
     (Settings has a **Copy** button for this so you don't have to type it.)
   - **Which API/SDKs are you planning to use?** tick **Web API**
   - Tick the box to agree to the terms, then click **Save**.
4. On your new app's page, click **Settings**. You'll see **Client ID**: a long jumble of letters and numbers. Copy it.
   (You do **not** need the "Client secret". Leave that alone.)
5. Back in the widget app's **Settings → Spotify**, paste the Client ID, then click **Connect Spotify**.
6. Your web browser opens a Spotify page. Click **Agree**. You'll see "✅ Spotify is connected!" and you can close that tab.
7. Play a song in Spotify and it shows up on the widget within a few seconds.

**Spotify troubleshooting**

| You see | What to do |
| --- | --- |
| "INVALID_CLIENT: Invalid redirect URI" in the browser | In your Spotify app's settings, check the Redirect URI is exactly `http://127.0.0.1:8888/callback` (it must say `127.0.0.1`, not `localhost`). |
| "Spotify said no…" on the widget | Make sure your account has Premium. On the Spotify dashboard, open your app → **User Management** and add your own Spotify email. |
| "Nothing playing right now" | Start playing something in Spotify (on any device). |
| "Controls need Spotify Premium." | Play/pause/skip only work with Premium. That's a Spotify rule. |
| "Port 8888 is busy" | Close other apps that might use it, or restart the laptop, then try Connect again. |

## Part 6: Pick your news (30 seconds)

1. In **Settings → News**, click the news sites you want (they turn blue). BBC News is on to start with.
2. Want a site that isn't listed? Find its **RSS feed** link (many sites have one; search for "<site name> RSS"), paste it under **Add another news site** and click **Add**.
3. Want to see more headlines at once? Turn on **Large news widget** (or right-click the widget → **Large size**).

The widget shows as many headlines as fit and flips to the next ones every 20 seconds. It gets new headlines every 15 minutes.

## Part 7: Add cities to the world clock (30 seconds)

1. In **Settings → World Clock**, type a city and click **Search**, then click the right one. You can add up to three.
2. Turn on **24-hour time** if you like.

Each city shows its time, whether it's already tomorrow (or still yesterday) there, and how many hours ahead or behind it is.

## The System Monitor widget

Nothing to set up. It shows how much of your processor (**CPU**) and **memory** is in use, how full your main disk (usually C:) is, and your current download (↓) and upload (↑) speed. A number turns orange above 90%.

## Moving widgets around and other options

- **Move a widget:** click and drag it anywhere.
- **Right-click any widget** for options: hide it, lock positions, change the photo, make the photo or news widget large, refresh the weather, news or calendar.
- **Lock widget positions** stops accidental dragging.
- **Start with Windows** (in Settings or the tray menu) opens your widgets automatically when you log in.
- **Reset widget positions** (tray menu) puts everything back on the right side.
- Widgets stay behind your normal windows and stay visible when you press **Win + D** to show the desktop.

## Quitting or uninstalling

- **Quit:** right-click the tray icon → **Quit Desktop Widgets**.
- **Uninstall:** Windows **Settings → Apps → Installed apps**, find **Desktop Widgets**, click **⋯** → **Uninstall**. Your settings live in `%APPDATA%\com.desktopwidgets.app`; delete that folder too if you want a totally clean slate.

---

## For the curious: running it from the source code

You only need this if you want to change how the widgets look or work.

1. Install **Node.js LTS** from https://nodejs.org (click the big LTS button, then Next → Next → Install).
2. Install **Rust** from https://rustup.rs (download `rustup-init.exe`, run it and press **Enter** for the default choices). It may ask you to install the "Visual Studio C++ Build Tools" first: let it.
3. Download this repo (green **Code** button → **Download ZIP**) and unzip it.
4. Open the unzipped folder, click the address bar at the top of File Explorer, type `cmd` and press **Enter**. A black command window opens in that folder.
5. Type `npm install` and press Enter (a few seconds).
6. Type `npm run dev` and press Enter. The first time takes several minutes while Rust builds everything. Then your widgets appear.
7. To make your own installer, type `npm run build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"`. It shows up in `src-tauri\target\release\bundle\nsis`.

Publishing a new version for everyone? See **[RELEASING.md](RELEASING.md)**.

### How it's built

- **Tauri** shows normal web pages (HTML/CSS/JavaScript) as windows, using Windows' built-in WebView2. **Rust** does everything else.
- `ui/widgets/` has one HTML/CSS/JS page per widget, and `ui/settings/` is the Settings window. Edit these to change how things look.
- `ui/bridge.js` is how the pages talk to the Rust side (`window.widgets.getWeather()` and so on).
- `src-tauri/src/` is the Rust side:
  - `lib.rs` starts the app; `widgets.rs` makes the widget windows and their right-click menu; `tray.rs` is the tray icon.
  - `desktop.rs` puts the widgets on the desktop layer, behind your other windows.
  - `spotify.rs` (Spotify sign-in with PKCE, so no secret is stored), `calendar.rs` + `ics.rs` (reads calendars and repeating events), `news.rs`, `services.rs` (weather and Claude status), `system.rs` (battery, CPU, memory).
  - `store.rs` saves settings; `secret.rs` encrypts your calendar links and Spotify sign-in with Windows' own protection (DPAPI); `migrate.rs` imports settings from version 1.
  - `updater.rs` checks GitHub for new versions. Updates are signed, so the app only installs updates made with this project's private key.
- `.github/workflows/` builds and tests every change on a real Windows computer, and makes releases.
- Your settings are stored in `%APPDATA%\com.desktopwidgets.app\settings.json`. Private things (calendar links, Spotify sign-in) are encrypted there and never leave your computer except to talk to Google/Spotify.
