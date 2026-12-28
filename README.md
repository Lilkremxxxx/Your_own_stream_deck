# Deck

Biến iPad, iPhone và máy Android cũ thành Stream Deck cho PC Windows, qua mạng nhà.

## Tải về

1. Tải file zip mới nhất ở trang [Releases](https://github.com/Lilkremxxxx/Stream_deck_plug/releases), giải nén vào một folder cố định. Giữ `deck.exe` và `WebView2Loader.dll` cạnh nhau.
2. Mở `deck.exe`. File chưa có chữ ký số nên Windows có thể cảnh báo; nếu bạn tin nguồn tải, bấm **More info → Run anyway**.
3. Khi Windows hỏi về tường lửa, chọn **Allow** cho mạng riêng (Private), nếu không điện thoại và máy tính bảng sẽ không vào được.

Cần Windows 11, hoặc Windows 10 có [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Dùng

1. Cửa sổ Deck hiện ra để chỉnh nút. Đóng cửa sổ thì Deck thu xuống khay hệ thống và vẫn chạy; chuột phải vào icon khay để thoát.
2. Bấm **Ghép thiết bị**, dùng camera của iPad, iPhone hoặc Android quét mã QR. Thiết bị phải ở cùng mạng Wi-Fi với PC.
3. Trên iPad hoặc iPhone: Chia sẻ → Thêm vào MH chính, để mở toàn màn hình. Xoay ngang được nếu khóa xoay đang tắt.
4. Muốn Deck tự mở khi đăng nhập: bật **Tự chạy cùng Windows** trong cửa sổ Deck.

## Tường lửa

Thiết bị khác chỉ vào được khi Windows cho phép cổng 8787. Nếu lỡ bấm Cancel ở hộp hỏi, mở **Allow an app through Windows Firewall** và tích ô Private cho Deck. Hoặc tạo luật trước khi mở Deck lần đầu, trong PowerShell quyền admin tại folder chứa `deck.exe`:

```powershell
New-NetFirewallRule -DisplayName Deck -Direction Inbound -Protocol TCP -LocalPort 8787 -RemoteAddress LocalSubnet -Program "$PWD\deck.exe" -Action Allow
```

## Cách hoạt động

- `src/win.rs`: mic, âm lượng, phím và media, chạy trong một luồng riêng.
- `src/ui.rs`: cửa sổ và icon khay, hiển thị bằng WebView2 có sẵn trong Windows 11.
- `src/main.rs`: server, ghép thiết bị, lưu bố cục vào `%APPDATA%\Deck`.
- `src/mail.rs`, `src/chat.rs`, `src/machine.rs`: Gmail, thông báo Windows và máy khác.
- `web/`: deck (`index.html`) và cửa sổ chỉnh sửa (`pc.html`).

Thiết bị chỉ gửi mã nút. Phím tắt nằm trên PC và chỉ PC sửa được.

## Gmail

1. Bật xác minh 2 bước cho tài khoản Google, rồi tạo **mật khẩu ứng dụng** tại https://myaccount.google.com/apppasswords.
2. Trong cửa sổ Deck, mục **Gmail**, nhập địa chỉ và mật khẩu ứng dụng đó. Thêm bao nhiêu tài khoản cũng được, thư gộp vào một ô.

Deck chỉ đọc: không đánh dấu đã đọc, không tải nội dung thư. Nó hiện thư chưa đọc trong hộp đến, trừ nhóm Quảng cáo và Mạng xã hội. Mật khẩu nằm trong Windows Credential Manager, không gửi xuống iPad. Người gửi, địa chỉ và tiêu đề thư thì có gửi xuống các thiết bị đã ghép.

## Messenger, Instagram

Hai dịch vụ này không có API cho tài khoản cá nhân, nên Deck đọc thông báo mà chúng hiện trong Windows.

1. Trên PC, mở Messenger hoặc Instagram trong Chrome hay Edge, đăng nhập và cho phép trang gửi thông báo. Trình duyệt phải đang chạy.
2. Bật thông báo trong Windows: Settings → System → Notifications.
3. Thêm nút **Messenger, Instagram** vào deck.

Deck chỉ giữ thông báo của Messenger, Facebook và Instagram, bỏ qua mọi app khác. Người gửi và nội dung tin hiện trong thông báo được gửi xuống các thiết bị đã ghép.

## Theo dõi máy khác

Xem CPU, RAM, swap và các dịch vụ của một máy khác, ví dụ mini PC hay server, chạy Windows, Linux hoặc macOS. Hai máy nối nhau qua [Tailscale](https://tailscale.com) hoặc cùng mạng nhà.

1. Trên máy cần theo dõi, cài [Glances](https://github.com/nicolargo/glances) (bản 4 hoặc 5, cần Python; bản 5 cần Python 3.11 trở lên) rồi chạy, thay bằng IP Tailscale của chính máy đó:

   ```
   pip install "glances[web]"
   glances -w -B 100.x.y.z
   ```

2. Trong cửa sổ Deck, mục **Theo dõi máy khác**, nhập IP đó và cổng 61208. Muốn xem dịch vụ có đang chạy không thì thêm dạng `Web:80, API:3000`.

Glances không hỏi mật khẩu, ai vào được địa chỉ đó đều xem được thông tin máy. Vì vậy hãy dùng `-B` với IP Tailscale, đừng dùng `0.0.0.0`. Deck chưa hỗ trợ Glances có đặt mật khẩu. "Đang chạy" nghĩa là cổng có trả lời, không phải dịch vụ không có lỗi.

## Macro

Chọn một nút phím tắt, đổi sang **Macro nhiều bước**, rồi thêm bước: nhấn phím, gõ chữ, chờ, mở ứng dụng. Ví dụ quay màn hình bằng OBS:

1. Trong OBS → Settings → Hotkeys, gán cùng một phím, ví dụ Ctrl + Alt + R, cho cả **Start Recording** và **Stop Recording**.
2. Trong Deck: **Mở ứng dụng** OBS Studio, rồi **Nhấn phím** Ctrl + Alt + R. Deck tự chờ OBS hiện cửa sổ.

Bấm nút lần đầu là mở OBS và quay, bấm lần nữa là dừng quay.

## Giới hạn hiện tại

- Nút mic tắt mọi micro của Windows, nên mọi app đều mất mic cùng lúc.
- Nếu tắt Deck khi mic đang tắt, lần mở sau Deck chỉ bật lại mic mặc định. Mic khác thì bật trong Cài đặt âm thanh.
- "Tắt tiếng Discord" gửi Ctrl + Shift + D. Muốn dùng khi đang chơi game, hãy gán phím này trong Discord → Cài đặt → Phím tắt.
- Kết nối là HTTP: máy khác trong mạng nhà có thể nghe lén. Đừng dùng trên Wi-Fi công cộng.
- Windows không cho gửi phím tới app chạy quyền admin, trừ khi Deck cũng chạy quyền admin.
- Nút mặt trời trên deck giữ màn hình luôn sáng khi Deck đang mở trên màn hình; nên cắm sạc. Sau khi mở lại Deck, chạm một lần bất kỳ để nó chạy tiếp.
- Nếu router cấp địa chỉ mới cho PC, thiết bị phải ghép lại. Đặt IP cố định cho PC trong router để tránh.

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
