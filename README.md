<div align="center">

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/hero-still.webp">
  <img src="docs/hero.webp" width="100%" alt="Deck trên iPad và iPhone: tắt mic bằng một chạm, vuốt chỉnh âm lượng, tự đổi trang khi mở game, báo khi một dịch vụ ngừng chạy">
</picture>

# Deck

**Biến iPad, iPhone và máy Android cũ thành Stream Deck cho PC Windows, qua mạng nhà.**

[Tải về](#tải-về) · [Dùng](#dùng) · [Hướng dẫn từng phần](#hướng-dẫn-từng-phần) · [Giới hạn](#giới-hạn-hiện-tại) · [Tự build](#tự-build)

</div>

## Làm được gì

| Tính năng | Chi tiết |
|---|---|
| **Mic, âm lượng, nhạc** | Tắt mic bằng một chạm, kể cả khi đang chơi game toàn màn hình. Mọi thiết bị đổi theo cùng lúc. |
| **Phím tắt và macro** | Một nút có thể mở ứng dụng, chờ, gõ chữ rồi nhấn phím. |
| **Trang theo ứng dụng** | Mở game thì hiện trang Game, thoát ra thì về trang cũ. |
| **Gmail** | Thư chưa đọc của nhiều tài khoản trong một ô. Deck chỉ đọc, không sửa hộp thư. |
| **Theo dõi máy và link** | CPU, RAM, swap và dịch vụ của mini PC hay server. Có gì ngừng chạy thì báo ngay trên deck. |

Thiết bị chỉ cần trình duyệt, không phải cài app.

## Sửa nút ngay trên PC

Kéo nút tới ô bất kỳ, đổi tên, màu, biểu tượng và kích thước. Thay đổi hiện ngay trên các thiết bị.

<img src="docs/editor.webp" width="100%" alt="Cửa sổ Deck trên PC: danh sách nút bên trái, bố cục iPad ở giữa, phần chỉnh nút bên phải">

## Tải về

1. Tải file zip mới nhất ở trang [Releases](https://github.com/Lilkremxxxx/Your_own_stream_deck/releases), giải nén vào một folder cố định. Giữ `deck.exe` và `WebView2Loader.dll` cạnh nhau.
2. Mở `deck.exe`. File chưa có chữ ký số nên Windows có thể cảnh báo; nếu bạn tin nguồn tải, bấm **More info → Run anyway**.
3. Khi Windows hỏi về tường lửa, chọn **Allow** cho mạng riêng (Private), nếu không điện thoại và máy tính bảng sẽ không vào được.

| Thiết bị | Cần có |
|---|---|
| **PC** | Windows 11, hoặc Windows 10 có [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) |
| **iPad, iPhone** | iPadOS hoặc iOS 16 trở lên |
| **Android** | Chrome 105 trở lên |

## Dùng

1. Cửa sổ Deck hiện ra để chỉnh nút. Đóng cửa sổ thì Deck thu xuống khay hệ thống và vẫn chạy; chuột phải vào icon khay để thoát.
2. Bấm **Ghép thiết bị**, dùng camera của iPad, iPhone hoặc Android quét mã QR. Thiết bị phải ở cùng mạng Wi-Fi với PC.
3. Trên iPad hoặc iPhone: Chia sẻ → Thêm vào MH chính, để mở toàn màn hình. Xoay ngang được nếu khóa xoay đang tắt.
4. Muốn Deck tự mở khi đăng nhập: bật **Tự chạy cùng Windows** trong cửa sổ Deck.

## Hướng dẫn từng phần

<details>
<summary><b>Thiết bị không vào được: mở tường lửa</b></summary>
<br>

Thiết bị khác chỉ vào được khi Windows cho phép cổng 8787. Nếu lỡ bấm Cancel ở hộp hỏi, mở **Allow an app through Windows Firewall** và tích ô Private cho Deck. Hoặc tạo luật trước khi mở Deck lần đầu, trong PowerShell quyền admin tại folder chứa `deck.exe`:

```powershell
New-NetFirewallRule -DisplayName Deck -Direction Inbound -Protocol TCP -LocalPort 8787 -RemoteAddress LocalSubnet -Program "$PWD\deck.exe" -Action Allow
```

</details>

<details>
<summary><b>Nối Gmail</b></summary>
<br>

1. Bật xác minh 2 bước cho tài khoản Google, rồi tạo **mật khẩu ứng dụng** tại https://myaccount.google.com/apppasswords.
2. Trong cửa sổ Deck, mở mục **Gmail**, nhập địa chỉ và mật khẩu ứng dụng đó rồi bấm **Kiểm tra và thêm**. Thêm bao nhiêu tài khoản cũng được, thư gộp vào một ô.

Deck chỉ đọc: không đánh dấu đã đọc, không tải nội dung thư. Nó hiện thư chưa đọc trong hộp đến, trừ nhóm Quảng cáo và Mạng xã hội. Mật khẩu nằm trong Windows Credential Manager, không gửi xuống iPad. Người gửi, địa chỉ và tiêu đề thư thì có gửi xuống các thiết bị đã ghép.

</details>

<details>
<summary><b>Theo dõi mini PC, server</b></summary>
<br>

Xem CPU, RAM, swap và các dịch vụ của nhiều máy cùng lúc. **PC này** có sẵn, không cần cài gì. Máy khác, ví dụ mini PC hay server, chạy Windows, Linux hoặc macOS đều được. Hai máy nối nhau qua [Tailscale](https://tailscale.com) hoặc cùng mạng nhà.

1. Trên máy khác cần theo dõi, cài [Glances](https://github.com/nicolargo/glances) (bản 4 hoặc 5, cần Python; bản 5 cần Python 3.11 trở lên) rồi chạy, thay bằng IP Tailscale của chính máy đó:

   ```
   pip install "glances[web]"
   glances -w -B 100.x.y.z
   ```

2. Trong cửa sổ Deck, mở mục **Theo dõi máy**, dán link hoặc IP của máy, đặt tên, bấm **Kiểm tra** rồi **Thêm máy này**. Bấm vào một máy để thêm dịch vụ của nó cũng theo cách đó: dán link, hoặc chỉ nhập số cổng trên máy ấy.
3. Mỗi nút **Theo dõi máy** hiện một máy: bấm vào nút rồi chọn ở mục **Máy**. Thiết bị chỉ nhận tên máy và số liệu, không nhận địa chỉ.

Glances không hỏi mật khẩu, ai vào được địa chỉ đó đều xem được thông tin máy. Vì vậy hãy dùng `-B` với IP Tailscale, đừng dùng `0.0.0.0`. Deck chưa hỗ trợ Glances có đặt mật khẩu. "Đang chạy" nghĩa là cổng có trả lời, không phải dịch vụ không có lỗi.

</details>

<details>
<summary><b>Cảnh báo và nút theo link</b></summary>
<br>

Nút **Theo dõi link, gửi lệnh** làm được hai việc, dùng một hoặc cả hai:

- **Link theo dõi:** Deck mở link đó 15 giây một lần. Nút tô đỏ khi link không trả lời, trả về 404, 410 hoặc lỗi 5xx.
- **Gửi lệnh:** chạm 2 lần để gửi một yêu cầu POST hoặc GET tới link khác, ví dụ webhook khởi động lại dịch vụ. Deck không tự đi theo link chuyển hướng.

Khi một link, một dịch vụ hoặc cả máy đang theo dõi ngừng trả lời 2 lần liên tiếp, các thiết bị đang mở Deck hiện cảnh báo đỏ, và báo lại khi nó chạy. Thứ đã hỏng từ trước khi mở Deck chỉ tô đỏ, không báo.

Link có thể chứa mã bí mật nên chỉ lưu trên PC, trong `%APPDATA%\Deck\layout.json` (không mã hóa). Thiết bị chỉ nhận tên nút và trạng thái.

</details>

<details>
<summary><b>Tự mở trang theo ứng dụng</b></summary>
<br>

Tạo một folder, bấm vào nó rồi chọn ứng dụng ở **Tự mở trang này khi bạn dùng** (ứng dụng phải đang mở). Khi ứng dụng đó lên trước, deck sang trang này. Rời đi khoảng 1 giây thì deck về trang cũ. Trang bạn tự mở bằng tay thì deck để yên.

Danh sách ứng dụng chỉ nằm trên PC, thiết bị chỉ biết cần mở trang nào. Ứng dụng tải từ Microsoft Store có thể không hiện trong danh sách.

</details>

<details>
<summary><b>Macro nhiều bước, ví dụ với OBS</b></summary>
<br>

Chọn một nút phím tắt, đổi sang **Macro nhiều bước**, rồi thêm bước: nhấn phím, gõ chữ, chờ, mở ứng dụng. Ví dụ quay màn hình bằng OBS:

1. Trong OBS → Settings → Hotkeys, gán cùng một phím, ví dụ Ctrl + Alt + R, cho cả **Start Recording** và **Stop Recording**.
2. Trong Deck: **Mở ứng dụng** OBS Studio, rồi **Nhấn phím** Ctrl + Alt + R. Deck tự chờ OBS hiện cửa sổ.

Bấm nút lần đầu là mở OBS và quay, bấm lần nữa là dừng quay.

</details>

<details>
<summary><b>Sao lưu và chia sẻ bố cục</b></summary>
<br>

Mở mục **Bố cục** trong cửa sổ Deck:

- **Sao lưu ra file** giữ đủ mọi nút, kể cả link và chữ trong macro. Link có thể chứa mã bí mật, nên đừng gửi file này cho người khác. File không gồm tài khoản Gmail và danh sách máy theo dõi.
- **Xuất để chia sẻ** giữ phím tắt, tên nút và tên ứng dụng; bỏ link, chữ gõ trong macro và máy theo dõi.
- **Chọn file** để nhập. Deck kiểm tra file, liệt kê từng macro và link, rồi bạn mới bấm thay. Macro có thể gõ lệnh vào máy bạn, nên chỉ nhập file của người bạn tin. Link bị bỏ trừ khi bạn tích **Giữ link**.

Bố cục cũ lấy lại được bằng **Hoàn tác**. Nếu đã đóng cửa sổ, nhập lại file `%APPDATA%\Deck\layout-old.json`.

</details>

## Giới hạn hiện tại

- Nút mic tắt mọi micro của Windows, nên mọi app đều mất mic cùng lúc.
- Nếu tắt Deck khi mic đang tắt, lần mở sau Deck chỉ bật lại mic mặc định. Mic khác thì bật trong Cài đặt âm thanh.
- "Tắt tiếng Discord" gửi Ctrl + Shift + D. Muốn dùng khi đang chơi game, hãy gán phím này trong Discord → Cài đặt → Phím tắt.
- Kết nối là HTTP: máy khác trong mạng nhà có thể nghe lén. Đừng dùng trên Wi-Fi công cộng.
- Windows không cho gửi phím tới app chạy quyền admin, trừ khi Deck cũng chạy quyền admin.
- Nút mặt trời trên deck giữ màn hình luôn sáng khi Deck đang mở trên màn hình; nên cắm sạc. Sau khi mở lại Deck, chạm một lần bất kỳ để nó chạy tiếp.
- Nếu router cấp địa chỉ mới cho PC, thiết bị phải ghép lại. Đặt IP cố định cho PC trong router để tránh.

## Cách hoạt động

- `src/win.rs`: mic, âm lượng, phím và media, chạy trong một luồng riêng.
- `src/ui.rs`: cửa sổ và icon khay, hiển thị bằng WebView2 có sẵn trong Windows 11.
- `src/main.rs`: server, ghép thiết bị, lưu bố cục vào `%APPDATA%\Deck`.
- `src/mail.rs`, `src/machine.rs`, `src/link.rs`: Gmail, theo dõi máy và link.
- `web/`: deck (`index.html`) và cửa sổ chỉnh sửa (`pc.html`).

Thiết bị chỉ gửi mã nút. Phím tắt, macro và link nằm trên PC, không gửi xuống thiết bị, và chỉ PC sửa được.

## Tự build

Cần [rustup](https://rustup.rs), PowerShell 7 và Node.js (chỉ để kiểm thử). `build.ps1` tự lo phần link, không cần Visual Studio.

```powershell
./build.ps1 build --release   # target/release/deck.exe
./package.ps1                 # file zip trong dist/
```

```powershell
./build.ps1 test
node web/deck.test.mjs
./build.ps1 build; node tests/service.mjs
```

Ảnh động ở đầu trang dựng từ giao diện thật của Deck với dữ liệu giả, bằng [three.js](https://github.com/mrdoob/three.js), [Motion](https://github.com/motiondivision/motion) và [HyperFrames](https://github.com/heygen-com/hyperframes). Mã nguồn ở [docs/hero](docs/hero); cần thêm ffmpeg để xuất lại: `npm install`, rồi `npm run render`.

## Giấy phép

[MIT](LICENSE). Thông báo bản quyền của các thư viện đi kèm nằm trong `THIRD-PARTY.txt` của file zip, do `package.ps1` tự gom.

Deck là dự án cá nhân, không liên quan đến Elgato. "Stream Deck" là thương hiệu của họ.
