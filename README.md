<div align="center">

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/hero-still.webp">
  <img src="docs/hero.webp" width="100%" alt="Deck on an iPad and an iPhone: muting the mic with one tap, sliding the volume, switching pages when a game opens, and warning when a service stops">
</picture>

# Deck

**Give your old iPad or iPhone a second life as a Stream Deck for your Windows PC.**

[Download](#download) · [Getting started](#getting-started) · [Which devices work](#which-devices-work) · [Guides](#guides) · [Limitations](#limitations) · [Build it yourself](#build-it-yourself)

</div>

> [!NOTE]
> Deck speaks English and Vietnamese. The button at the top of the Deck window switches the PC and every paired device at once.

## Why Deck

Deck started with a 6th-generation iPad from 2018. It no longer gets new versions of iPadOS, but it still has a big, bright touch screen, and that is all a Stream Deck needs.

So put that old iPad or iPhone next to your keyboard. Deck fills it with buttons for your PC: mute the mic, change the volume, run shortcuts, and see your mail and servers at a glance. There is no extra hardware to buy and no app to install on the device. It opens Deck in the browser, over your home Wi-Fi.

## What it does

| Feature | Details |
|---|---|
| **Mic, volume, media** | Mute with one tap, even in a full-screen game. Every device changes at once. |
| **Shortcuts and macros** | One button can open an app, wait, type text and press keys. |
| **Pages that follow your apps** | Open a game and its page appears. Leave it and the previous page comes back. |
| **Gmail** | Unread mail from several accounts in one tile. Deck only reads; it never changes your mailbox. |
| **Computers and links** | CPU, RAM, swap and services of a mini PC or server. If something stops, the deck tells you. |

## Edit it on your PC

Drag a button to any cell and change its name, color, icon and size. Your devices update right away.

<img src="docs/editor.webp" width="100%" alt="The Deck window on the PC: buttons to add on the left, the iPad layout in the middle, and the settings of the selected button on the right">

## Download

1. Get the latest zip from [Releases](https://github.com/Lilkremxxxx/Your_own_stream_deck/releases) and extract it to a folder you will keep. Leave `deck.exe` and `WebView2Loader.dll` next to each other.
2. Open `deck.exe`. The file is not code-signed, so Windows may warn you. If you trust where you got it, choose **More info → Run anyway**.
3. When Windows asks about the firewall, choose **Allow** for private networks. Otherwise your phone and tablet cannot connect.

The PC needs Windows 11, or Windows 10 with the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Getting started

1. The Deck window opens so you can edit your buttons. Closing it sends Deck to the system tray, where it keeps running. To quit, right-click the tray icon.
2. Click **Pair a device** and scan the QR code with the camera of your iPad or iPhone. It must be on the same Wi-Fi as the PC.
3. In Safari, choose Share → Add to Home Screen to open Deck full screen. It rotates to landscape if rotation lock is off.
4. To start Deck when you sign in, turn on **Start with Windows** in the Deck window.

## Which devices work

| Device | Needs | Status |
|---|---|---|
| **iPad** | iPadOS 16 or later: iPad 5th generation (2017) or newer | Tested on an iPad 6th generation |
| **iPhone** | iOS 16 or later: iPhone 8 (2017) or newer | Tested on an iPhone 14 Plus |
| **Android** | Chrome 105 or later | Planned |

**Android is next.** The goal is the same: an old phone or tablet from a drawer becomes a deck. You can already pair one and open Deck in Chrome, but it has not been tested on a real Android device yet. If you try it, [open an issue and say how it went](https://github.com/Lilkremxxxx/Your_own_stream_deck/issues).

## Guides

<details>
<summary><b>A device cannot connect: open the firewall</b></summary>
<br>

Other devices can only connect if Windows allows port 8787. If you clicked Cancel when Windows asked, open **Allow an app through Windows Firewall** and tick Private for Deck. Or create the rule before you first open Deck, in PowerShell as administrator, from the folder that contains `deck.exe`:

```powershell
New-NetFirewallRule -DisplayName Deck -Direction Inbound -Protocol TCP -LocalPort 8787 -RemoteAddress LocalSubnet -Program "$PWD\deck.exe" -Action Allow
```

</details>

<details>
<summary><b>Connect Gmail</b></summary>
<br>

1. Turn on 2-Step Verification for your Google account, then create an **app password** at https://myaccount.google.com/apppasswords.
2. In the Deck window, open **Gmail**, enter your address and that app password, then click **Check and add**. Add as many accounts as you like; their mail shares one tile.

Deck only reads: it does not mark mail as read or download message bodies. It shows unread mail in your inbox, except the Promotions and Social tabs. Your password is kept in Windows Credential Manager and is never sent to your devices. The sender, address and subject of each mail are sent to paired devices.

</details>

<details>
<summary><b>Watch a mini PC or server</b></summary>
<br>

See the CPU, RAM, swap and services of several computers at once. **This PC** is built in and needs no setup. Other computers can run Windows, Linux or macOS, and connect through [Tailscale](https://tailscale.com) or your home network.

1. On the other computer, install [Glances](https://github.com/nicolargo/glances) (version 4 or 5; it needs Python, and version 5 needs Python 3.11 or later). Then run it with that computer's own Tailscale IP:

   ```
   pip install "glances[web]"
   glances -w -B 100.x.y.z
   ```

2. In the Deck window, open **Watch a computer**, paste the computer's link or IP, name it, click **Check**, then **Add this computer**. Click a computer to add its services the same way: paste a link, or just enter a port number on that computer.
3. Each **Watch a computer** button shows one computer: click the button and pick one under **Computer**. Devices receive only the name and the numbers, not the address.

Glances does not ask for a password, so anyone who can reach that address can see the computer's details. Use `-B` with the Tailscale IP, not `0.0.0.0`. Deck does not support password-protected Glances yet. "Running" means the port answers, not that the service is free of errors.

</details>

<details>
<summary><b>Alerts and link buttons</b></summary>
<br>

The **Watch or call a link** button does two things. Use one or both:

- **Link to watch**: Deck opens the link every 15 seconds. The button turns red when the link does not answer, or returns 404, 410 or a 5xx error.
- **On a double tap, send a command to a link**: sends a POST or GET request, for example to a webhook that restarts a service. Deck does not follow redirects.

When a link, a service or a whole computer fails to answer twice in a row, every device with Deck open shows a red alert, and another message when it is back. Anything that was already down when Deck started only turns red, without an alert.

Links may contain secrets, so they stay on the PC in `%APPDATA%\Deck\layout.json` (not encrypted). Devices receive only the button's name and state.

</details>

<details>
<summary><b>Switch pages with your apps</b></summary>
<br>

Create a folder, click it, then pick an app under **Open this page when you use**. The app must be running. When that app comes to the front, the deck switches to this page. About a second after you leave it, the deck goes back. Pages you open by hand are left alone.

The list of apps stays on the PC; devices only learn which page to open. Apps from the Microsoft Store may not appear in the list.

</details>

<details>
<summary><b>Macros, with OBS as an example</b></summary>
<br>

Select a shortcut button, switch it to **Multi-step macro**, then add steps: press keys, type text, wait, open an app. For example, to record your screen with OBS:

1. In OBS → Settings → Hotkeys, set the same keys, such as Ctrl + Alt + R, for both **Start Recording** and **Stop Recording**.
2. In Deck, add **Open an app** with OBS Studio, then **Press keys** with Ctrl + Alt + R. Deck waits for the OBS window to appear.

The first press opens OBS and starts recording. The next one stops it.

</details>

<details>
<summary><b>Back up and share your layout</b></summary>
<br>

Open **Layout** in the Deck window:

- **Back up to a file** keeps every button, including links and the text in macros. Links may contain secrets, so do not send this file to anyone. It does not include your Gmail accounts or the computers you watch.
- **Export to share** keeps shortcuts, button names and app names. It leaves out links, text typed by macros and watched computers.
- **Choose a file** imports a layout. Deck checks the file and lists every macro and link before you confirm. A macro can type commands into your computer, so only import files from people you trust. Links are dropped unless you tick **Keep links**.

**Undo** brings your old layout back. If you have already closed the window, import `%APPDATA%\Deck\layout-old.json`.

</details>

## Limitations

- The mic button mutes every microphone in Windows, so all apps lose the mic together.
- If you quit Deck while the mic is muted, the next start only unmutes the default mic. Unmute the others in Windows sound settings.
- The Discord button in the sample layout sends Ctrl + Shift + D. To use it while gaming, assign those keys in Discord → User Settings → Keybinds.
- The connection is plain HTTP, so another device on your home network could listen in. Do not use Deck on public Wi-Fi.
- Windows does not let Deck send keys to apps running as administrator unless Deck runs as administrator too.
- The sun button keeps the screen on while Deck is open on it, so plug the device in. After reopening Deck, tap anywhere once to resume it.
- If your router gives the PC a new address, you have to pair your devices again. Reserve an IP for the PC in your router to avoid this.

## How it works

- `src/win.rs`: mic, volume, keys and media, on a thread of its own.
- `src/ui.rs`: the window and tray icon, drawn with the WebView2 built into Windows 11.
- `src/main.rs`: the server and pairing; saves your layout in `%APPDATA%\Deck`.
- `src/mail.rs`, `src/machine.rs`, `src/link.rs`: Gmail, watched computers and links.
- `web/`: the deck (`index.html`) and the editor (`pc.html`). `en.json` is the English text; the text in the code is Vietnamese.

Devices only send a button's ID. Shortcuts, macros and links stay on the PC, are never sent to devices, and can only be edited there.

## Build it yourself

You need [rustup](https://rustup.rs), PowerShell 7 and Node.js (for the tests only). `build.ps1` takes care of linking, so Visual Studio is not required.

```powershell
./build.ps1 build --release   # target/release/deck.exe
./package.ps1                 # zip file in dist/
```

```powershell
./build.ps1 test
node web/deck.test.mjs; node tests/lang.mjs
./build.ps1 build; node tests/service.mjs; node tests/page.mjs
```

The animation at the top is made from Deck's real interface with made-up data, using [three.js](https://github.com/mrdoob/three.js), [Motion](https://github.com/motiondivision/motion) and [HyperFrames](https://github.com/heygen-com/hyperframes). Its source is in [docs/hero](docs/hero). To render it again you also need ffmpeg: run `npm install`, then `npm run render`.

## License

[MIT](LICENSE). The notices of the bundled libraries are in `THIRD-PARTY.txt` inside the zip, collected by `package.ps1`.

Deck is a personal project and is not affiliated with Elgato. "Stream Deck" is their trademark.
