# Deck

Biến iPad, iPhone và máy Android cũ thành Stream Deck cho PC Windows, qua mạng nhà.

## Chạy

```powershell
./build.ps1 build --release
./target/release/deck.exe
```

1. Cửa sổ Deck hiện ra để chỉnh nút. Đóng cửa sổ thì Deck thu xuống khay hệ thống và vẫn chạy; chuột phải vào icon khay để thoát.
2. Bấm **Ghép thiết bị**, dùng camera của iPad, iPhone hoặc Android quét mã QR.
3. Trên iPad hoặc iPhone: Chia sẻ → Thêm vào MH chính, để mở toàn màn hình. Xoay ngang được nếu khóa xoay đang tắt.
4. Muốn Deck tự mở khi đăng nhập: bật **Tự chạy cùng Windows** trong cửa sổ Deck.

Cần [rustup](https://rustup.rs). `build.ps1` tự lo phần link, không cần Visual Studio. Khi chép `deck.exe` đi nơi khác, chép kèm `WebView2Loader.dll` cạnh nó.

## Tường lửa

Thiết bị khác chỉ vào được khi Windows cho phép cổng 8787. Chạy lệnh này **trước khi mở Deck lần đầu**, trong PowerShell quyền admin tại folder dự án. Nếu Windows hỏi mà bạn bấm Hủy, nó có thể tạo luật chặn, và luật chặn thắng luật cho phép.

```powershell
New-NetFirewallRule -DisplayName Deck -Direction Inbound -Protocol TCP -LocalPort 8787 -RemoteAddress LocalSubnet -Program "$PWD\target\release\deck.exe" -Action Allow
```

## Cách hoạt động

- `src/win.rs`: mic, âm lượng, phím và media, chạy trong một luồng riêng.
- `src/ui.rs`: cửa sổ và icon khay, hiển thị bằng WebView2 có sẵn trong Windows 11.
- `src/main.rs`: server, ghép thiết bị, lưu bố cục vào `%APPDATA%\Deck`.
- `web/`: deck (`index.html`) và cửa sổ chỉnh sửa (`pc.html`).

Thiết bị chỉ gửi mã nút. Phím tắt nằm trên PC và chỉ PC sửa được.

## Gmail

1. Bật xác minh 2 bước cho tài khoản Google, rồi tạo **mật khẩu ứng dụng** tại https://myaccount.google.com/apppasswords.
2. Trong cửa sổ Deck, mục **Gmail**, nhập địa chỉ và mật khẩu ứng dụng đó. Thêm bao nhiêu tài khoản cũng được, thư gộp vào một ô.

Deck chỉ đọc: không đánh dấu đã đọc, không tải nội dung thư. Nó hiện thư chưa đọc trong hộp đến, trừ nhóm Quảng cáo và Mạng xã hội. Mật khẩu nằm trong Windows Credential Manager, không gửi xuống iPad. Người gửi, địa chỉ và tiêu đề thư thì có gửi xuống các thiết bị đã ghép.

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

## Kiểm thử

```powershell
./build.ps1 test
node web/deck.test.mjs
./build.ps1 build; node tests/service.mjs
```
