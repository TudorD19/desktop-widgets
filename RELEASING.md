# Releasing a new version

This is the guide for **you, the owner of this repo**. People who just use the app don't need it.

There are two parts: a **one-time setup** (about 10 minutes, do it once, ever) and the
**steps for each new version** (about 2 minutes of clicking, then a 15-minute wait).

---

## Why there's a "signing key"

The app updates itself. Before it installs an update, it checks the update's **signature**,
which is like a wax seal that only you can make. That way, even if someone hacked a
download link, nobody could trick everyone's app into installing something bad.

The seal is made with two matching keys:

| | What it is | Where it goes | Secret? |
| --- | --- | --- | --- |
| **Private key** (`desktop-widgets.key`) + its **password** | Makes the seal | Your computer, your password manager, and GitHub's secret storage | **Yes. Never share it, never put it in the code.** |
| **Public key** (`desktop-widgets.key.pub`) | Checks the seal | Inside the app (in `src-tauri/tauri.conf.json`) | No, anyone can see it |

> ⚠️ **Don't lose the private key or its password.** If you lose either one, the app can't
> update itself anymore. You'd have to make a new key, and everyone would need to download
> and install the app by hand once. Keep a copy somewhere safe (a password manager is best,
> or a USB stick in a drawer).

---

## One-time setup

### Step 1: Make your key (on your Windows computer)

1. If you don't have it yet, install **Node.js LTS** from https://nodejs.org (big LTS button → Next → Next → Install).
2. Press the **Windows key**, type `cmd`, and press **Enter**. A black window opens.
3. Copy this line, paste it into the black window (right-click pastes), and press **Enter**:

   ```
   npx @tauri-apps/cli signer generate -w "%USERPROFILE%\.tauri\desktop-widgets.key"
   ```

4. If it asks `Ok to proceed? (y)`, type `y` and press **Enter**.
5. It asks for a **password**. Make up a strong one, type it, press **Enter**, then type it again.
   (Nothing appears on screen while you type. That's normal.)
   **Save this password in your password manager right now.**
6. It prints "Your keypair was generated successfully". Two files now exist in
   `C:\Users\<you>\.tauri\`:
   - `desktop-widgets.key` (the **private** key)
   - `desktop-widgets.key.pub` (the **public** key)
7. Back up `desktop-widgets.key` (copy it to a USB stick, or paste its contents into your
   password manager next to the password).

### Step 2: Put the public key in the app

> ✅ Already done for the current key (ID `1319EEF6288AF8E9`). Only repeat this if you ever make a new key.

1. Open File Explorer, paste `%USERPROFILE%\.tauri` into the address bar and press **Enter**.
2. Right-click `desktop-widgets.key.pub` → **Open with** → **Notepad**. You'll see one long line of letters.
   Press **Ctrl+A** then **Ctrl+C** to copy it all.
3. On GitHub, open this repo, go to the file **`src-tauri/tauri.conf.json`**, and click the ✏️ pencil (Edit) button.
4. Find this line:

   ```
   "pubkey": "PASTE_YOUR_PUBLIC_KEY_HERE",
   ```

   Select just the words `PASTE_YOUR_PUBLIC_KEY_HERE` (keep the quotes around them) and press **Ctrl+V**.
5. Click **Commit changes…** → **Commit changes**.

### Step 3: Give GitHub the private key (as a secret)

GitHub needs the private key to seal each release it builds. "Secrets" are stored encrypted,
and nobody (not even you) can read them back after saving.

1. On GitHub, open this repo → **Settings** (top bar) → **Secrets and variables** (left side) → **Actions**.
2. Click **New repository secret**.
   - **Name:** `TAURI_SIGNING_PRIVATE_KEY`
   - **Secret:** open `desktop-widgets.key` in Notepad (same as step 2), **Ctrl+A**, **Ctrl+C**, then paste it here.
   - Click **Add secret**.
3. Click **New repository secret** again.
   - **Name:** `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
   - **Secret:** the password from step 1.
   - Click **Add secret**.

That's the whole setup. 🎉

---

## Each new version

1. **Change the version number.** On GitHub, open **`package.json`**, click ✏️, and change the
   `"version"` line, for example from `"2.0.0"` to `"2.0.1"`. (Small fixes: raise the last number.
   New features: raise the middle one, like `2.1.0`.) Click **Commit changes**.
   This is the only place the version number lives.
2. **Start the release.** Go to the **Actions** tab → click **Release** on the left →
   **Run workflow** → make sure the branch is `main` → green **Run workflow** button.
3. **Wait about 15 minutes.** GitHub builds the installer on a Windows computer, runs the tests,
   signs everything, and makes a **draft** release. (If the run turns red, click it to see why.
   The first step explains common problems, like a missing secret or a version number that was
   already used.)
4. **Publish it.** Go to the **Releases** page (right side of the repo's front page). You'll see
   the draft with these files:
   - `Desktop.Widgets_2.0.1_x64-setup.exe`: the installer people download
   - `Desktop.Widgets_2.0.1_x64-setup.exe.sig`: the seal for that installer
   - `latest.json`: tells the apps that a new version exists

   Click the ✏️ on the draft, write what changed if you like, and click **Publish release**.

Within a few hours, everyone's app notices the new version and asks to install it.
**Nothing reaches anyone until you click Publish**, so a draft is safe to delete if something looks wrong.

---

## Good to know

- **"Windows protected your PC"** still appears when people install by hand. Getting rid of it
  needs a paid code-signing certificate, which is a separate thing from the update key above.
  Updates that the app installs itself don't show this.
- **Testing a change before releasing:** every push and pull request runs **Build and test** in the
  Actions tab. Open a finished run and download **Desktop-Widgets-test-installer** at the bottom
  to try it. (Test installers can't update themselves; that's normal.)
- **Version 1.x users** (the old zip) need to install version 2 by hand once. After that, it updates itself.
- **Never** commit the `.key` file. This repo's `.gitignore` blocks `*.key` files as a safety net.
