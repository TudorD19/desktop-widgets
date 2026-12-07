# Desktop Widgets for Windows

Mac-style widgets that sit right on your desktop wallpaper, behind your other windows:

- 🎵 **Spotify**: the song that's playing, album art, a progress bar, and play/pause, next and back buttons
- ⛅ **Weather**: the temperature now plus a 6-day forecast (from Open-Meteo, free, no account)
- 🔋 **Battery**: your laptop's charge, and whether it's charging
- 🖼️ **Photo frame**: any picture you choose (pick several and they slowly rotate)
- 📅 **Calendar**: today's date and your next events from Google Calendar (or any calendar with an iCal link)
- ✳️ **Claude Status**: whether Claude is up or having problems, from Anthropic's public status page (checks every 2 minutes, click it to open the full status page)

![Widgets preview](docs/widgets-preview.png)

![Claude Status widget, normal and during an incident](docs/claude-status-preview.png)

![Calendar widget, with events and before setup](docs/calendar-preview.png)

*(Previews use sample data.)*

**It costs nothing to run.** It's a normal Windows app. It never uses Claude or any AI, so no tokens are used, ever.

---

## Part 1: Get the app running (about 2 minutes)

1. Download **`Desktop-Widgets-Windows.zip`** from this repo's **Releases** page (right side of the GitHub page), then unzip it (right-click it → **Extract All…**).
2. Move the extracted **`Desktop Widgets`** folder somewhere it can stay forever, for example `C:\Users\<you>\Desktop Widgets` or your Documents folder. (If you turn on "Start with Windows" and later move the folder, you'll need to turn that setting off and on again.)
3. Open the folder and double-click **`Desktop Widgets.exe`**.
4. Windows may show a blue box saying **"Windows protected your PC"**. That's because the app is homemade and not "signed" by a company. Click **More info** → **Run anyway**. You only need to do this once.
5. The widgets appear on the right side of your desktop, and a **Settings** window opens.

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

## Moving widgets around and other options

- **Move a widget:** click and drag it anywhere.
- **Right-click any widget** for options: hide it, lock positions, change the photo, refresh the weather.
- **Lock widget positions** stops accidental dragging.
- **Start with Windows** (in Settings or the tray menu) opens your widgets automatically when you log in.
- **Reset widget positions** (tray menu) puts everything back on the right side.
- Widgets stay behind your normal windows and stay visible when you press **Win + D** to show the desktop.

## Quitting or uninstalling

- **Quit:** right-click the tray icon → **Quit Desktop Widgets**.
- **Uninstall:** first turn off **Start with Windows**, quit the app, then delete the `Desktop Widgets` folder. Your settings live in `%APPDATA%\Desktop Widgets`; delete that folder too if you want a totally clean slate.

---

## For the curious: running it from the source code

You only need this if you want to change how the widgets look or work.

1. Install **Node.js LTS** from https://nodejs.org (click the big LTS button, then Next → Next → Install).
2. Download this repo (green **Code** button → **Download ZIP**) and unzip it.
3. Open the unzipped folder, click the address bar at the top of File Explorer, type `cmd` and press **Enter**. A black command window opens in that folder.
4. Type `npm install` and press Enter. Wait for it to finish (a minute or two).
5. Type `npm start` and press Enter. Your widgets appear.
6. To make your own installer (`Desktop Widgets Setup.exe`), type `npm run dist`. It shows up in the `dist` folder.

### How it's built

- **Electron**: lets a normal web page (HTML/CSS/JavaScript) run as a desktop app.
- `src/main.js` creates the widget windows, tray icon and settings window.
- `src/desktop-pin.js` puts the widgets on the desktop layer (it uses the tiny `koffi` library to call a Windows function).
- `src/spotify.js` handles Spotify sign-in (PKCE, so no secret is stored) and the Spotify Web API.
- `src/widgets/` has one HTML/CSS/JS page per widget. Edit these to change how they look.
- Your Spotify sign-in is stored encrypted with Windows' own protection, in `%APPDATA%\Desktop Widgets\settings.json`.
